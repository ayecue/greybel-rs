import type { WorkerLike } from 'duplex-driver-worker';
import { workspace, Disposable, FileSystemWatcher, Uri } from 'vscode';
import { BaseLanguageClient, LanguageClientOptions, MessageTransports } from 'vscode-languageclient/lib/browser/main';

import type { LanguageServerHost } from './launcher';
import { LanguageServerWorker } from './language-server-worker';
import { BrowserWorkerFactory, WorkerLauncher } from './launcher/worker';
import { SECTION } from './settings';

class WorkerLanguageClient extends BaseLanguageClient {
  readonly #startWorker: () => WorkerLike;

  constructor(id: string, name: string, clientOptions: LanguageClientOptions, startWorker: () => WorkerLike) {
    super(id, name, clientOptions);
    this.#startWorker = startWorker;
  }

  protected createMessageTransports(_encoding: string): Promise<MessageTransports> {
    return Promise.resolve(LanguageServerWorker.connect(this.#startWorker()));
  }
}

export class LanguageServer implements LanguageServerHost, Disposable {
  readonly #extensionUri: Uri;
  readonly #fileWatcher: FileSystemWatcher = workspace.createFileSystemWatcher('**/*');
  #client: BaseLanguageClient | undefined;

  /** Runs lsp-web of the extension at `extensionUri` in a web worker. */
  constructor(extensionUri: Uri) {
    this.#extensionUri = extensionUri;
  }

  dispose(): void {
    void this.#client?.stop();
    this.#fileWatcher.dispose();
  }

  /** Starts the language server and resolves with its client when ready. */
  async start(): Promise<BaseLanguageClient> {
    this.#client = this.#createClient();

    this.#client.registerProposedFeatures();
    await this.#client.start();

    return this.#client;
  }

  #createClient(): BaseLanguageClient {
    const clientOptions: LanguageClientOptions = {
      documentSelector: [{ language: 'greyscript' }],
      synchronize: {
        configurationSection: SECTION,
        fileEvents: this.#fileWatcher
      },
      diagnosticCollectionName: 'greyscript',
      // The server validates all documents in this dialect (greybel-lsp's InitializationOptions).
      initializationOptions: { dialect: 'greyscript' },
      middleware: {
        provideDocumentSemanticTokens: () => {
          return undefined;
        },
        provideFoldingRanges: () => {
          return undefined;
        }
      }
    };
    const client = new WorkerLanguageClient(
      'greyscript-language-server',
      'GreyScript Language Server',
      clientOptions,
      () => new WorkerLauncher(this.#extensionUri, 'lsp-web', new BrowserWorkerFactory()).start()
    );

    LanguageServerWorker.serveFiles(client);

    return client;
  }
}

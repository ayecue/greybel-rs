import type { WorkerLike } from 'duplex-driver-worker';
import { Disposable, Uri } from 'vscode';
import { BaseLanguageClient, LanguageClientOptions, MessageTransports } from 'vscode-languageclient/lib/browser/main';

import type { LanguageServerHost } from '../launcher';
import { LanguageServerConfiguration } from './configuration';
import { LanguageServerWorker } from './worker';
import { BrowserWorkerFactory, WorkerLauncher } from '../launcher/web-assembly/worker';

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
  readonly #configuration = new LanguageServerConfiguration();
  #client: BaseLanguageClient | undefined;
  #configurationWatcher: Disposable | undefined;

  /** Runs lsp-web of the extension at `extensionUri` in a web worker. */
  constructor(extensionUri: Uri) {
    this.#extensionUri = extensionUri;
  }

  dispose(): void {
    this.#configurationWatcher?.dispose();
    void this.#client?.stop();
  }

  /** Starts the language server and resolves with its client when ready. */
  async start(): Promise<BaseLanguageClient> {
    this.#client = this.#createClient();

    this.#client.registerProposedFeatures();
    await this.#client.start();
    this.#configurationWatcher = this.#configuration.watch(this.#client);

    return this.#client;
  }

  #createClient(): BaseLanguageClient {
    const clientOptions: LanguageClientOptions = {
      documentSelector: [{ language: 'greyscript' }],
      diagnosticCollectionName: 'greyscript',
      // The server validates all documents in this dialect (greybel-lsp's InitializationOptions).
      initializationOptions: { dialect: 'greyscript' },
      middleware: {
        ...this.#configuration.createMiddleware(),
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

import { workspace, Disposable, FileSystemWatcher, Uri } from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from 'vscode-languageclient/node';

import type { LanguageServerHost } from './launcher';
import { LanguageServerWorker } from './language-server-worker';
import { ProcessLauncher } from './launcher/process';
import { WorkerLauncher, type WorkerFactory } from './launcher/worker';
import { SECTION } from './settings';

export class LanguageServer implements LanguageServerHost, Disposable {
  readonly #extensionUri: Uri;
  readonly #workers: WorkerFactory | undefined;
  readonly #fileWatcher: FileSystemWatcher = workspace.createFileSystemWatcher('**/*');
  #client: LanguageClient | undefined;

  /** Runs the native greybel-lsp of the extension at `extensionUri`, or its WebAssembly build in workers of `workers`. */
  constructor(extensionUri: Uri, workers?: WorkerFactory) {
    this.#extensionUri = extensionUri;
    this.#workers = workers;
  }

  dispose(): void {
    void this.#client?.stop();
    this.#fileWatcher.dispose();
  }

  /** Starts the language server and resolves with its client when ready. */
  async start(): Promise<LanguageClient> {
    const workers = this.#workers;
    const serverOptions: ServerOptions =
      workers === undefined
        ? {
            command: new ProcessLauncher(this.#extensionUri, 'greybel-lsp').getBinaryPath(),
            transport: TransportKind.stdio
          }
        : () =>
            Promise.resolve(
              LanguageServerWorker.connect(new WorkerLauncher(this.#extensionUri, 'lsp-web', workers).start())
            );

    const clientOptions: LanguageClientOptions = {
      documentSelector: [{ scheme: 'file', language: 'greyscript' }],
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

    this.#client = new LanguageClient(
      'greyscript-language-server',
      'GreyScript Language Server',
      serverOptions,
      clientOptions
    );

    if (workers !== undefined) LanguageServerWorker.serveFiles(this.#client);
    this.#client.registerProposedFeatures();
    await this.#client.start();

    return this.#client;
  }
}

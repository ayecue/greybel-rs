import { Disposable, Uri } from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from 'vscode-languageclient/node';

import type { LanguageServerHost } from '../launcher';
import { LanguageServerConfiguration } from './configuration';
import { LanguageServerWorker } from './worker';
import { GreybelProgram } from '../launcher/greybel-program';

import { WorkerLauncher, type WorkerFactory } from '../launcher/web-assembly/worker';

export class LanguageServer implements LanguageServerHost, Disposable {
  readonly #extensionUri: Uri;
  readonly #server: GreybelProgram | WorkerFactory;
  readonly #configuration = new LanguageServerConfiguration();
  #client: LanguageClient | undefined;
  #configurationWatcher: Disposable | undefined;

  /**
   * Runs `greybel lsp` of a [`GreybelProgram`] as the window's child, or the WebAssembly build of the extension at
   * `extensionUri` in workers of a [`WorkerFactory`].
   */
  constructor(extensionUri: Uri, server: GreybelProgram | WorkerFactory) {
    this.#extensionUri = extensionUri;
    this.#server = server;
  }

  dispose(): void {
    this.#configurationWatcher?.dispose();
    void this.#client?.stop();
  }

  /** Starts the language server and resolves with its client when ready. */
  async start(): Promise<LanguageClient> {
    const server = this.#server;
    const serverOptions: ServerOptions =
      server instanceof GreybelProgram
        ? { command: server.programPath('greybel-lsp'), args: [], transport: TransportKind.stdio }
        : () =>
            Promise.resolve(
              LanguageServerWorker.connect(new WorkerLauncher(this.#extensionUri, 'lsp-web', server).start())
            );

    const clientOptions: LanguageClientOptions = {
      documentSelector: [{ scheme: 'file', language: 'greyscript' }],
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

    this.#client = new LanguageClient(
      'greyscript-language-server',
      'GreyScript Language Server',
      serverOptions,
      clientOptions
    );

    if (!(server instanceof GreybelProgram)) LanguageServerWorker.serveFiles(this.#client);
    this.#client.registerProposedFeatures();
    await this.#client.start();
    this.#configurationWatcher = this.#configuration.watch(this.#client);

    return this.#client;
  }
}

import { WorkerHost, type WorkerLike } from 'duplex-driver-worker';
import { ClientChannel, LanguageServerConnection } from 'greybel-lsp-web';
import { Uri } from 'vscode';
import type { BaseLanguageClient, MessageTransports } from 'vscode-languageclient';

import { WorkspaceDocumentProvider } from '../workspace/document-provider';

/** Connects to the WebAssembly language server and registers its workspace file handlers. */
export class LanguageServerWorker {
  /** Connects to the language server in `worker`, which stops once the connection closes. */
  static connect(worker: WorkerLike): MessageTransports {
    const host = new WorkerHost(worker, { server: { channelClass: ClientChannel } });

    void host.channels.server.closeEvent.then(() => host.close());

    const { reader, writer } = new LanguageServerConnection(host.channels.server);

    return { reader, writer };
  }

  /** Handles the worker's `custom/read-file` and `custom/find-files` requests through the workspace. */
  static serveFiles(client: BaseLanguageClient): void {
    const documents = new WorkspaceDocumentProvider();

    client.onRequest('custom/read-file', ({ uri }: { uri: string }) => documents.readText(Uri.parse(uri)));
    client.onRequest('custom/find-files', ({ include, exclude }: { include: string; exclude?: string }) =>
      documents.findFiles(include, exclude)
    );
  }
}

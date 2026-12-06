import { EditorChannel as DocumentsChannel } from 'greybel-documents-host-provider';
import { PageChannel } from 'greybel-io-web';
import { EditorChannel, type EditorRouter } from 'greybel-runtime';
import { TerminalChannel } from 'greyhack-terminal-text';
import type { DaemonSession } from 'greybel-daemon-client/web';

import type { PreviewOutput } from '../preview/source-list';
import { WorkspaceDocumentProvider } from '../workspace/document-provider';
import { TerminalPage } from './terminal-page';

export class RuntimeConnection {
  readonly runtime: EditorChannel;
  readonly page: TerminalPage;
  readonly #session: DaemonSession;

  constructor(session: DaemonSession, editor: EditorRouter, preview: PreviewOutput) {
    this.#session = session;
    this.page = new TerminalPage(new TerminalChannel(session.transport), preview);
    this.runtime = new EditorChannel(session.transport).use(editor);
    new PageChannel(session.transport).use(this.page);
    new DocumentsChannel(session.transport).use(new WorkspaceDocumentProvider());
  }

  close(): void {
    this.page.end();
    this.runtime.close();
    this.#session.close();
  }
}

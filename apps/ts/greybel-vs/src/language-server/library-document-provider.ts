import {
  type Disposable,
  languages,
  type TextDocument,
  type TextDocumentContentProvider,
  type Uri,
  workspace
} from 'vscode';

import type { ProjectServer } from '../project';

/** Opens the GreyScript modules Greybel ships, such as `greybel:util`, read-only from the language server. */
export class LibraryDocumentProvider implements TextDocumentContentProvider, Disposable {
  static readonly SCHEME = 'greybel';

  readonly #server: Promise<ProjectServer>;
  readonly #registrations: Disposable[];

  constructor(server: Promise<ProjectServer>) {
    this.#server = server;
    this.#registrations = [
      workspace.registerTextDocumentContentProvider(LibraryDocumentProvider.SCHEME, this),
      workspace.onDidOpenTextDocument((document) => this.#assignLanguage(document))
    ];
  }

  async provideTextDocumentContent(uri: Uri): Promise<string> {
    const server = await this.#server;
    const source = await server.sendRequest<string | null>('custom/library-module', { uri: uri.toString() });

    return source ?? '';
  }

  dispose(): void {
    for (const registration of this.#registrations) registration.dispose();
  }

  #assignLanguage(document: TextDocument): void {
    if (document.uri.scheme !== LibraryDocumentProvider.SCHEME || document.languageId === 'greyscript') return;
    void languages.setTextDocumentLanguage(document, 'greyscript');
  }
}

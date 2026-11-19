import vscode, { Uri } from 'vscode';
import { EditorChannel } from 'greybel-api-reference-web/editor';

import { createApiReferencePage } from './api-reference/page';
import { WorkbenchEditor } from './api-reference/workbench-editor';
import { Feature } from './feature';
import { PageConnection } from './webview/page-connection';

export class ApiReference extends Feature {
  readonly #extensionUri: Uri;
  #panel: vscode.WebviewPanel | undefined;

  constructor(extensionUri: Uri) {
    super();
    this.#extensionUri = extensionUri;
    this.own(
      vscode.commands.registerCommand('greybel.api', () => this.open()),
      { dispose: () => this.#panel?.dispose() }
    );
  }

  open(): void {
    if (this.#panel !== undefined) {
      this.#panel.reveal();

      return;
    }

    const panel = vscode.window.createWebviewPanel('greyScriptAPI', 'GreyScript API', vscode.ViewColumn.Beside, {
      enableScripts: true,
      localResourceRoots: [this.#extensionUri]
    });

    new PageConnection(panel, (driver) => new EditorChannel(driver).use(new WorkbenchEditor()));
    panel.webview.html = createApiReferencePage(panel.webview, this.#extensionUri);
    panel.onDidDispose(() => {
      this.#panel = undefined;
    });
    this.#panel = panel;
  }
}

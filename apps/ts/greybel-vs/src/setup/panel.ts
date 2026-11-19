import vscode, { type Uri } from 'vscode';

import type { PageRequest } from './messages';
import { createSetupPage } from './page';
import { SetupSession } from './session';
import type { SetupTool } from './tool';

/** The `Grey Hack Setup` webview: the setup page and its session. */
export class SetupPanel implements vscode.Disposable {
  static readonly TITLE = 'Grey Hack Setup';

  readonly panel: vscode.WebviewPanel;

  constructor(extensionUri: Uri, tool: SetupTool) {
    this.panel = vscode.window.createWebviewPanel('greybelSetup', SetupPanel.TITLE, vscode.ViewColumn.Active, {
      enableScripts: true,
      localResourceRoots: [vscode.Uri.joinPath(extensionUri, 'dist')],
      retainContextWhenHidden: true
    });

    const session = new SetupSession(tool, (event) => void this.panel.webview.postMessage(event));

    this.panel.webview.onDidReceiveMessage((request: PageRequest) => session.receive(request));
    this.panel.webview.html = createSetupPage(this.panel.webview, extensionUri);
  }

  dispose(): void {
    this.panel.dispose();
  }
}

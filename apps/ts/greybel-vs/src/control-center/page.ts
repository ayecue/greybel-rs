import { Uri, type Webview } from 'vscode';

const SCRIPT = 'dist/control-center.js';
const STYLE = 'dist/control-center.css';
/** Origin of the page's Preact modules, which dist/control-center.js imports. */
const PREACT_ORIGIN = 'https://cdn.jsdelivr.net';

export function createControlCenterPage(webview: Webview, extensionUri: Uri): string {
  const script = webview.asWebviewUri(Uri.joinPath(extensionUri, SCRIPT));
  const style = webview.asWebviewUri(Uri.joinPath(extensionUri, STYLE));
  const policy = [
    "default-src 'none'",
    `script-src ${webview.cspSource} ${PREACT_ORIGIN}`,
    `style-src ${webview.cspSource}`,
    `font-src ${webview.cspSource}`
  ].join('; ');

  return `<!DOCTYPE html>
<html>
  <head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="${policy}">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Greybel</title>
    <link rel="stylesheet" href="${style}">
  </head>
  <body>
    <div id="control-center">
      <p class="note">Loading the control center from ${PREACT_ORIGIN}.</p>
    </div>
    <script type="module" src="${script}"></script>
  </body>
</html>`;
}

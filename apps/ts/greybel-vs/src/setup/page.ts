import { Uri, type Webview } from 'vscode';

const SCRIPT = 'dist/setup.js';
const STYLE = 'dist/setup.css';
/** Origin of the page's Preact modules, which dist/setup.js imports. */
const PREACT_ORIGIN = 'https://cdn.jsdelivr.net';

export function createSetupPage(webview: Webview, extensionUri: Uri): string {
  const script = webview.asWebviewUri(Uri.joinPath(extensionUri, SCRIPT));
  const style = webview.asWebviewUri(Uri.joinPath(extensionUri, STYLE));
  const policy = [
    "default-src 'none'",
    `script-src ${webview.cspSource} ${PREACT_ORIGIN}`,
    `style-src ${webview.cspSource}`
  ].join('; ');

  return `<!DOCTYPE html>
<html>
  <head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="${policy}">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Grey Hack Setup</title>
    <link rel="stylesheet" href="${style}">
  </head>
  <body>
    <div id="setup">
      <p class="note">Loading the setup page from ${PREACT_ORIGIN}. If it doesn't appear, run <code>greybel setup</code> in a terminal.</p>
    </div>
    <script type="module" src="${script}"></script>
  </body>
</html>`;
}

import { ExtensionContext } from 'vscode';

import { FeatureContainer } from './feature-container';
import { LanguageServer } from './language-server/web-client';
import { WebAssemblyProgramSuite } from './launcher/web-assembly/program-suite';
import { BrowserWorkerFactory } from './launcher/web-assembly/worker';
import { UnavailableCommand } from './commands/unavailable';

export async function activate(context: ExtensionContext) {
  const { extensionUri } = context;
  const programs = new WebAssemblyProgramSuite(
    extensionUri,
    new BrowserWorkerFactory(),
    new LanguageServer(extensionUri)
  );
  const features = FeatureContainer.create(extensionUri, programs, context.workspaceState, {
    unavailability:
      'VS Code for the Web has no connection to Grey Hack. Use VS Code on the desktop to import into the game.'
  });

  context.subscriptions.push(
    programs,
    features,
    new UnavailableCommand(
      'greybel.daemon.update',
      "This window's daemon runs in a worker of the extension, which updates with the extension."
    )
  );

  return features;
}

export function deactivate() {}

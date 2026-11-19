import { ExtensionContext } from 'vscode';

import { FeatureContainer } from './feature-container';
import { LanguageServer } from './language-client-web';
import { WebAssemblyProgramSuite } from './launcher/web-assembly-program-suite';
import { BrowserWorkerFactory } from './launcher/worker';

export async function activate(context: ExtensionContext) {
  const { extensionUri } = context;
  const programs = new WebAssemblyProgramSuite(
    extensionUri,
    new BrowserWorkerFactory(),
    new LanguageServer(extensionUri)
  );
  const features = await FeatureContainer.create(extensionUri, programs);

  context.subscriptions.push(programs, features);
}

export function deactivate() {}

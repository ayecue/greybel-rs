import { ExtensionContext, Uri } from 'vscode';

import { FeatureContainer } from './feature-container';
import { ImportCommand } from './import';
import { LanguageServer } from './language-client';
import type { ProgramSuite } from './launcher';
import { NativeProgramSuite } from './launcher/native-program-suite';
import { NodeWorkerFactory } from './launcher/node-worker';
import { ProcessLauncher } from './launcher/process';
import { WebAssemblyNotice } from './launcher/web-assembly-notice';
import { WebAssemblyProgramSuite } from './launcher/web-assembly-program-suite';
import { GameSetupCommand } from './setup';
import { UnavailableCommand } from './unavailable-command';

export async function activate(context: ExtensionContext) {
  const { extensionUri } = context;
  // The native programs in dist/bin can't run everywhere: Android refuses to run files in an app's own folders, and a
  // folder can be mounted without permission to run programs. The WebAssembly programs then run in Node workers.
  const startError = await new ProcessLauncher(extensionUri, 'greybel-builder').tryLaunch();
  let programs: ProgramSuite;

  if (startError === undefined) {
    programs = new NativeProgramSuite(extensionUri);
  } else {
    const workers = new NodeWorkerFactory(Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js'));

    programs = new WebAssemblyProgramSuite(extensionUri, workers, new LanguageServer(extensionUri, workers));
  }

  const features = await FeatureContainer.create(extensionUri, programs);

  context.subscriptions.push(programs, features);

  if (startError === undefined) {
    context.subscriptions.push(
      new ImportCommand(features.builderTasks, features.projects),
      new GameSetupCommand(extensionUri, new ProcessLauncher(extensionUri, 'greyhack-setup').getBinaryPath())
    );
  } else {
    const unavailableReason = `can't run on this system (${startError.message})`;

    context.subscriptions.push(
      new UnavailableCommand(
        'greybel.import',
        `Importing into Grey Hack needs greybel-builder, which ${unavailableReason}.`
      ),
      new UnavailableCommand(
        'greybel.setupGame',
        `Setting up Grey Hack needs greyhack-setup, which ${unavailableReason}.`
      )
    );
    void new WebAssemblyNotice(context.globalState).show(startError.message);
  }
}

export function deactivate() {}

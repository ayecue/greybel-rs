import { ExtensionContext, Uri } from 'vscode';
import { DaemonFailure } from 'greybel-daemon-client';

import { FeatureContainer } from './feature-container';
import { ImportCommand } from './commands/import';
import { LanguageServer } from './language-server/native-client';
import type { ProgramSuite } from './launcher';
import { DaemonUpdate } from './launcher/native/daemon-update';
import { GreybelProgram } from './launcher/greybel-program';
import { NativeProgramSuite } from './launcher/native/program-suite';
import { NodeWorkerFactory } from './launcher/web-assembly/node-worker';
import { ExtensionToolchain } from './launcher/toolchain/extension-toolchain';
import { ToolchainVersion } from './launcher/toolchain/version';
import { ToolchainOffer } from './launcher/toolchain/offer';
import { WebAssemblyNotice } from './launcher/web-assembly/notice';
import { WebAssemblyProgramSuite } from './launcher/web-assembly/program-suite';
import { SetupSession } from './setup/session';
import { SetupTool } from './setup/tool';
import { UnavailableCommand } from './commands/unavailable';

export async function activate(context: ExtensionContext) {
  const { extensionUri } = context;
  const toolchain = new ExtensionToolchain();
  const offer = new ToolchainOffer(toolchain, context.globalState);
  let program: GreybelProgram | undefined;
  let startError: Error | undefined;

  // Android refuses to run files in an app's folders and folders can be mounted noexec; WebAssembly programs then
  // run in Node workers. The daemon can also be a version the window can't use.
  try {
    program = await GreybelProgram.find(extensionUri, toolchain);
    startError = program === undefined ? undefined : await program.tryLaunch();
  } catch (error) {
    startError = error instanceof Error ? error : new Error(String(error));
  }

  const nativeProgram = program !== undefined && startError === undefined ? program : undefined;

  context.subscriptions.push(offer);

  if (nativeProgram === undefined) {
    const workers = new NodeWorkerFactory(Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js'));
    const programs = new WebAssemblyProgramSuite(extensionUri, workers, new LanguageServer(extensionUri, workers));
    const reason =
      startError === undefined
        ? `greybel ${ToolchainVersion.VERSION}, which isn't installed`
        : `greybel, which can't run on this system (${startError.message})`;
    const features = FeatureContainer.create(extensionUri, programs, context.workspaceState, {
      unavailability: `Grey Hack needs ${reason}.`
    });
    const daemonUpdate = new DaemonUpdate(true);

    context.subscriptions.push(
      programs,
      features,
      new UnavailableCommand('greybel.import', `Importing into Grey Hack needs ${reason}.`),
      new UnavailableCommand('greybel.setupGame', `Setting up Grey Hack needs ${reason}.`),
      daemonUpdate
    );

    if (startError instanceof DaemonFailure && startError.versionRefusal?.isProviderUpdate) {
      daemonUpdate.offer(startError);
    } else if (startError === undefined) {
      void offer.show();
    } else {
      void new WebAssemblyNotice(context.globalState).show(startError.message);
    }

    return features;
  }

  const daemonUpdate = new DaemonUpdate();
  const programs: ProgramSuite = new NativeProgramSuite(extensionUri, nativeProgram, (failure) =>
    daemonUpdate.offer(failure)
  );
  const setupTool = new SetupTool(nativeProgram);
  const features = FeatureContainer.create(extensionUri, programs, context.workspaceState, {
    tool: setupTool,
    createSetup: (post) => new SetupSession(setupTool, post)
  });

  context.subscriptions.push(
    daemonUpdate,
    programs,
    features,
    new ImportCommand(features.builderTasks, features.projects, features.jobs)
  );

  return features;
}

export function deactivate() {}

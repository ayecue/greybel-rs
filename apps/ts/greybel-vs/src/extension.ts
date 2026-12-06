import { ExtensionContext, Uri } from 'vscode';
import { DaemonFailure } from 'greybel-daemon-client';

import { FeatureContainer } from './feature-container';
import { ImportCommand } from './commands/import';
import { LanguageServer } from './language-server/native-client';
import { GreybelProgram } from './daemon/greybel-program';
import { NativeDaemon } from './daemon/native';
import { ExtensionToolchain } from './daemon/toolchain/installation';
import { ToolchainOffer } from './daemon/toolchain/offer';
import { ToolchainVersion } from './daemon/toolchain/version';
import { DaemonUpdate } from './daemon/update';
import { WebAssemblyDaemon } from './daemon/web-assembly/host';
import { NodeWorkerFactory } from './daemon/web-assembly/node-worker';
import { WebAssemblyNotice } from './daemon/web-assembly/notice';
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
    const daemon = new WebAssemblyDaemon(extensionUri, workers);
    const languageServer = new LanguageServer(extensionUri, workers);
    const reason =
      startError === undefined
        ? `greybel ${ToolchainVersion.VERSION}, which isn't installed`
        : `greybel, which can't run on this system (${startError.message})`;
    const features = FeatureContainer.create(
      extensionUri,
      daemon.dispatcher,
      languageServer,
      undefined,
      context.workspaceState,
      { unavailability: `Grey Hack needs ${reason}.` }
    );
    const daemonUpdate = new DaemonUpdate(true);

    context.subscriptions.push(
      daemon,
      languageServer,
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
  const daemon = new NativeDaemon(nativeProgram, (failure) => daemonUpdate.offer(failure));
  const languageServer = new LanguageServer(extensionUri, nativeProgram);
  const setupTool = new SetupTool(nativeProgram);
  const features = FeatureContainer.create(
    extensionUri,
    daemon.dispatcher,
    languageServer,
    daemon.worldStorage,
    context.workspaceState,
    { tool: setupTool, createSetup: (post) => new SetupSession(setupTool, post) }
  );

  context.subscriptions.push(
    daemonUpdate,
    languageServer,
    features,
    new ImportCommand(features.builderTasks, features.projects, features.jobs)
  );

  return features;
}

export function deactivate() {}

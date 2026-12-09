import { ExtensionContext, Uri } from 'vscode';
import { DaemonAccess, DaemonFailure } from 'greybel-daemon-client';

import { FeatureContainer } from './feature-container';
import { ImportCommand } from './commands/import';
import { LanguageServer } from './language-server/native-client';
import { GreybelProgram } from './daemon/greybel-program';
import { NativeDaemon } from './daemon/native';
import { ExtensionToolchain } from './daemon/toolchain/installation';
import { ToolchainPrompt } from './daemon/toolchain/prompt';
import { ToolchainVersion } from './daemon/toolchain/version';
import { WebAssemblyDaemon } from './daemon/web-assembly/host';
import { NodeWorkerFactory } from './daemon/web-assembly/node-worker';
import { WebAssemblyNotice } from './daemon/web-assembly/notice';
import { SetupSession } from './setup/session';
import { SetupTool } from './setup/tool';
import { DoctorClient } from './doctor/client';
import { DaemonUpdate } from './doctor/daemon-update';
import { DaemonUpdatePrompt } from './doctor/daemon-update-prompt';
import { DoctorTool } from './doctor/tool';
import { UnavailableCommand } from './commands/unavailable';
import { Configuration } from './settings/configuration';

export async function activate(context: ExtensionContext) {
  const { extensionUri } = context;
  const toolchain = new ExtensionToolchain();
  const toolchainPrompt = new ToolchainPrompt(toolchain, context.globalState);
  const getAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port);
  const daemonUpdate = new DaemonUpdate(getAccess);
  let program: GreybelProgram | undefined;
  let startError: Error | undefined;

  // WebAssembly workers run when native programs cannot; daemon startup is deferred until first use.
  try {
    program = await toolchain.find();
    await program?.probe();
  } catch (error) {
    startError = error instanceof Error ? error : new Error(String(error));
  }

  const nativeProgram = program !== undefined && startError === undefined ? program : undefined;

  context.subscriptions.push(toolchainPrompt);

  if (nativeProgram === undefined) {
    const workers = new NodeWorkerFactory(Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js'));
    const daemon = new WebAssemblyDaemon(extensionUri, workers);
    const languageServer = new LanguageServer(extensionUri, workers);
    const isDevelopment = ToolchainVersion.isDevelopment(toolchain.version);
    const absence = isDevelopment ? "a development build that isn't installed" : "which isn't installed";
    const reason =
      startError === undefined
        ? `greybel ${toolchain.version}, ${absence}`
        : `the native programs, which can't run on this system (${startError.message})`;
    const features = FeatureContainer.create(
      extensionUri,
      daemon.dispatcher,
      languageServer,
      undefined,
      context.workspaceState,
      {
        unavailability: `Grey Hack needs ${reason}.`,
        doctorUnavailability: `Greybel's checks need ${reason}.`,
        canInstall: startError === undefined && !isDevelopment
      }
    );
    const daemonUpdatePrompt = new DaemonUpdatePrompt(daemonUpdate, true);

    context.subscriptions.push(
      daemon,
      languageServer,
      features,
      new UnavailableCommand('greybel.import', `Importing into Grey Hack needs ${reason}.`),
      new UnavailableCommand('greybel.setupGame', `Setting up Grey Hack needs ${reason}.`),
      daemonUpdatePrompt
    );

    if (startError instanceof DaemonFailure && startError.versionRefusal?.isProviderUpdate) {
      daemonUpdatePrompt.show(startError);
    } else if (startError === undefined) {
      void toolchainPrompt.show();
    } else {
      void new WebAssemblyNotice(context.globalState).show(startError.message);
    }

    return features;
  }

  const daemonUpdatePrompt = new DaemonUpdatePrompt(daemonUpdate);
  const daemon = new NativeDaemon(nativeProgram, (failure) => daemonUpdatePrompt.show(failure), getAccess);
  const doctorClient = new DoctorClient(daemon.dispatcher);
  const doctorTool = new DoctorTool(doctorClient, daemonUpdate, toolchain.folder);
  const languageServer = new LanguageServer(extensionUri, nativeProgram);
  const setupTool = new SetupTool(doctorClient);
  const features = FeatureContainer.create(
    extensionUri,
    daemon.dispatcher,
    languageServer,
    daemon.worldStorage,
    context.workspaceState,
    { setupTool, doctorTool, createSetup: (post) => new SetupSession(setupTool, post) }
  );

  context.subscriptions.push(
    daemonUpdatePrompt,
    languageServer,
    features,
    new ImportCommand(features.builderTasks, features.projects, features.jobs)
  );

  return features;
}

export function deactivate() {}

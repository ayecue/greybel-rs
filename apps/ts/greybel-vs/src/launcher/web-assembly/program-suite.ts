import { Builds } from 'greybel-builder';
import { ChannelRole, createRelay, WebDaemon } from 'greybel-daemon-client/web';
import { Runtime } from 'greybel-runtime';
import type { Uri } from 'vscode';

import type { LanguageServerHost, Peer, ProgramSuite, RuntimeLauncher } from '..';
import { DaemonLauncher, type ProgramTask } from '../daemon';
import { WorkerLauncher, type WorkerFactory } from './worker';
import { WebAssemblyWorldService } from './world-service';

const DOCUMENTS = 'greybel-documents';
const TERMINAL_TEXT = 'greybel-terminal-text';
const IO = 'greybel-io';

const PROGRAM_SCRIPTS: Readonly<Record<string, string>> = {
  'greybel-runtime': 'runtime-web',
  'greybel-builder': 'builder-web',
  'greyhack-world-server': 'world-web'
};

export class WebAssemblyProgramSuite implements ProgramSuite {
  readonly languageServer: LanguageServerHost;
  readonly builder: DaemonLauncher;
  readonly runtime: RuntimeLauncher;
  readonly world: WebAssemblyWorldService;
  readonly #daemon: WebDaemon;

  /** `languageServer` must run lsp-web in workers created by `workers`. */
  constructor(extensionUri: Uri, workers: WorkerFactory, languageServer: LanguageServerHost) {
    const connect = () => this.#daemon.connect();

    this.#daemon = new WebDaemon(
      new WorkerLauncher(extensionUri, 'daemon-web', workers).start(),
      Object.keys(PROGRAM_SCRIPTS),
      (program) => new WorkerLauncher(extensionUri, PROGRAM_SCRIPTS[program]!, workers).start()
    );
    this.languageServer = languageServer;
    this.builder = new DaemonLauncher(connect, {}, () => WebAssemblyProgramSuite.#createBuilderTask());
    this.world = new WebAssemblyWorldService(connect);
    this.runtime = {
      launch: (seed: string | undefined, title: string): Promise<Peer> =>
        new DaemonLauncher(connect, {}, () => this.#createRuntimeTask(seed, title)).launch()
    };
  }

  dispose(): void {
    this.#daemon.dispose();
    this.languageServer.dispose();
  }

  static #createBuilderTask(): ProgramTask {
    return {
      program: 'greybel-builder',
      args: [],
      kind: 'build',
      title: 'VS Code build',
      relays: [createRelay(Builds.channel, ChannelRole.Provider), createRelay(DOCUMENTS, ChannelRole.Client)]
    };
  }

  #createRuntimeTask(seed: string | undefined, title: string): ProgramTask {
    return {
      program: 'greybel-runtime',
      args: [],
      services: seed === undefined ? [] : [this.world.createServiceUse(seed)],
      kind: 'run',
      title,
      relays: [
        createRelay(Runtime.channel, ChannelRole.Provider),
        createRelay(TERMINAL_TEXT, ChannelRole.Provider),
        createRelay(IO, ChannelRole.Client),
        createRelay(DOCUMENTS, ChannelRole.Client)
      ]
    };
  }
}

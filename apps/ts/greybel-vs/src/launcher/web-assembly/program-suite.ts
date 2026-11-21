import { Builds } from 'greybel-builder';
import { ChannelRole, relayOf, WebDaemon } from 'greybel-daemon-client/web';
import { Runtime } from 'greybel-runtime';
import type { Uri } from 'vscode';

import type { LanguageServerHost, Peer, ProgramSuite, RuntimeLauncher } from '..';
import { DaemonLauncher, type ProgramTask } from '../daemon';
import { WorkerLauncher, type WorkerFactory } from './worker';
import { WebAssemblyWorldService } from './world-service';

/** Protocols the programs use besides their own. */
const DOCUMENTS = 'greybel-documents';
const TERMINAL_TEXT = 'greybel-terminal-text';
const IO = 'greybel-io';

/** The worker script in dist/ of each program the daemon worker starts. */
const PROGRAM_SCRIPTS: Readonly<Record<string, string>> = {
  'greybel-runtime': 'runtime-web',
  'greybel-builder': 'builder-web',
  'greyhack-world-server': 'world-web'
};

/**
 * The WebAssembly programs, run by a daemon in a worker of the window, as the machine's daemon runs the native ones:
 * it starts a builder per task, a runtime per debug session and a world server per seed, whose world is in the
 * window's memory. Used by VS Code for the Web and when desktop native programs cannot execute.
 */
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
    this.builder = new DaemonLauncher(connect, {}, () => WebAssemblyProgramSuite.#builderTask());
    this.world = new WebAssemblyWorldService(connect);
    this.runtime = {
      launch: (seed: string | undefined): Promise<Peer> =>
        new DaemonLauncher(connect, {}, () => this.#runtimeTask(seed)).launch()
    };
  }

  dispose(): void {
    this.#daemon.dispose();
    this.languageServer.dispose();
  }

  static #builderTask(): ProgramTask {
    return {
      program: 'greybel-builder',
      args: [],
      kind: 'build',
      title: 'VS Code build',
      relays: [relayOf(Builds.channel, ChannelRole.Provider), relayOf(DOCUMENTS, ChannelRole.Client)]
    };
  }

  /** The runtime of a launch: with `seed`, the daemon starts the seed's world server with it. */
  #runtimeTask(seed: string | undefined): ProgramTask {
    return {
      program: 'greybel-runtime',
      args: [],
      services: seed === undefined ? [] : [this.world.serviceOf(seed)],
      kind: 'run',
      title: 'VS Code debug session',
      relays: [
        relayOf(Runtime.channel, ChannelRole.Provider),
        relayOf(TERMINAL_TEXT, ChannelRole.Provider),
        relayOf(IO, ChannelRole.Client),
        relayOf(DOCUMENTS, ChannelRole.Client)
      ]
    };
  }
}

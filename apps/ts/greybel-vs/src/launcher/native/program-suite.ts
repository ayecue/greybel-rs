import { Uri } from 'vscode';
import { Builds } from 'greybel-builder';
import { ChannelRole, DaemonAccess, DaemonConnection, DaemonFailure, relayOf } from 'greybel-daemon-client';
import { Runtime } from 'greybel-runtime';

import { LanguageServer } from '../../language-server/native-client';
import type { Peer, ProgramSuite, RuntimeLauncher } from '..';
import { Configuration } from '../../settings';
import { DaemonLauncher, type ProgramSource, type ProgramTask } from '../daemon';
import type { GreybelProgram } from '../greybel-program';
import { NativeWorldService } from './world-service';

/** Protocols the builder program uses besides its own. */
const DOCUMENTS = 'greybel-documents';
/** Protocols the runtime program uses besides its own. */
const TERMINAL_TEXT = 'greybel-terminal-text';
const IO = 'greybel-io';

/**
 * The native programs of the toolchain: `greybel-lsp` as the window's child, and a `greybel-builder` per task and a
 * `greybel-runtime` per debug session as tasks of this machine's daemon, which also runs the world servers the windows
 * share.
 */
export class NativeProgramSuite implements ProgramSuite {
  readonly languageServer: LanguageServer;
  readonly builder: DaemonLauncher;
  readonly runtime: RuntimeLauncher;
  readonly world: NativeWorldService;
  /**
   * Runs the programs of `program`; `onDaemonFailure` receives why the window couldn't use the daemon, such as an
   * older daemon's refusal of its version.
   */
  constructor(
    extensionUri: Uri,
    program: GreybelProgram,
    onDaemonFailure: (failure: DaemonFailure) => void = () => {}
  ) {
    const connect = async () => {
      try {
        return await DaemonConnection.openOrStart(
          DaemonAccess.createForPort(new Configuration().getSettings().daemon.port),
          program.daemonCommand
        );
      } catch (error) {
        if (error instanceof DaemonFailure) onDaemonFailure(error);

        throw error;
      }
    };

    this.languageServer = new LanguageServer(extensionUri, program);
    this.builder = new DaemonLauncher(connect, NativeProgramSuite.#programSource(program), () =>
      NativeProgramSuite.#builderTask()
    );
    this.world = new NativeWorldService(
      program,
      () => {
        const configuration = new Configuration();

        return {
          port: configuration.getSettings().daemon.port,
          idleTimeout: configuration.getSettings().world.idleTimeout,
          folder: configuration.getSettings().world.folder
        };
      },
      connect
    );
    this.runtime = {
      launch: (seed: string | undefined): Promise<Peer> =>
        new DaemonLauncher(connect, NativeProgramSuite.#programSource(program), () => this.#runtimeTask(seed)).launch()
    };
  }

  dispose(): void {
    this.world.dispose();
    this.languageServer.dispose();
  }

  /** The programs of `program`'s toolchain version, or of its dist/bin folder in a development build. */
  static #programSource(program: GreybelProgram): ProgramSource {
    return { toolchain: program.toolchainRequest, folder: program.taskFolder };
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

  /**
   * The runtime of a launch: with `seed`, the daemon starts the seed's world server with it; without, a launch runs in
   * Grey Hack.
   */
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

import { Uri } from 'vscode';
import { Builds } from 'greybel-builder';
import { ChannelRole, DaemonAccess, DaemonConnection, DaemonFailure, createRelay } from 'greybel-daemon-client';
import { Runtime } from 'greybel-runtime';

import { LanguageServer } from '../../language-server/native-client';
import type { Peer, ProgramSuite, RuntimeLauncher } from '..';
import { Configuration } from '../../settings';
import { DaemonLauncher, type ProgramSource, type ProgramTask } from '../daemon';
import type { GreybelProgram } from '../greybel-program';
import { NativeWorldService } from './world-service';

const DOCUMENTS = 'greybel-documents';
const TERMINAL_TEXT = 'greybel-terminal-text';
const IO = 'greybel-io';

export class NativeProgramSuite implements ProgramSuite {
  readonly languageServer: LanguageServer;
  readonly builder: DaemonLauncher;
  readonly runtime: RuntimeLauncher;
  readonly world: NativeWorldService;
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
    this.builder = new DaemonLauncher(connect, NativeProgramSuite.#createProgramSource(program), () =>
      NativeProgramSuite.#createBuilderTask()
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
      launch: (seed: string | undefined, title: string): Promise<Peer> =>
        new DaemonLauncher(connect, NativeProgramSuite.#createProgramSource(program), () =>
          this.#createRuntimeTask(seed, title)
        ).launch()
    };
  }

  dispose(): void {
    this.world.dispose();
    this.languageServer.dispose();
  }

  static #createProgramSource(program: GreybelProgram): ProgramSource {
    return { toolchain: program.toolchainRequest, folder: program.taskFolder };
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

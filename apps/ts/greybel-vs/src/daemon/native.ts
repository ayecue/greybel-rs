import { DaemonAccess, DaemonConnection, DaemonFailure, type DaemonSession } from 'greybel-daemon-client';
import { WorldServiceDescription } from 'greybel-runtime-client';

import { Configuration } from '../settings/configuration';
import type { GreybelProgram } from './greybel-program';
import { ProgramDispatcher } from './dispatcher';
import { WorldService, WorldStorage } from './world';

/** Connects to the daemon on the configured port and starts it if it's absent. */
export class NativeDaemon {
  readonly dispatcher: ProgramDispatcher;
  readonly worldStorage: WorldStorage;
  readonly #program: GreybelProgram;
  readonly #onFailure: (failure: DaemonFailure) => void;

  constructor(program: GreybelProgram, onFailure: (failure: DaemonFailure) => void = () => {}) {
    const connect = () => this.#connect();
    const createService = () => this.#createWorldService();

    this.#program = program;
    this.#onFailure = onFailure;
    this.dispatcher = new ProgramDispatcher(
      connect,
      { toolchain: program.toolchainRequest, folder: program.taskFolder },
      WorldService.createNative(connect, createService, () => new Configuration().getSettings().daemon.port)
    );
    this.worldStorage = new WorldStorage(connect, createService);
  }

  async #connect(): Promise<DaemonSession> {
    try {
      return await DaemonConnection.openOrStart(
        DaemonAccess.createForPort(new Configuration().getSettings().daemon.port),
        this.#program.daemonCommand
      );
    } catch (error) {
      if (error instanceof DaemonFailure) this.#onFailure(error);

      throw error;
    }
  }

  #createWorldService(): WorldServiceDescription {
    const { idleTimeout, folder } = new Configuration().getSettings().world;
    const worlds = folder || process.env.GREYBEL_WORLDS || '';

    return new WorldServiceDescription({
      programFolder: this.#program.taskFolder,
      toolchain: this.#program.toolchainRequest,
      worlds: worlds === '' ? undefined : worlds,
      idleTimeout
    });
  }
}

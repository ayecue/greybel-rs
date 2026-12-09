import { DaemonAccess, DaemonConnection, DaemonFailure, type DaemonSession } from 'greybel-daemon-client';
import { WorldServiceDescription } from 'greybel-runtime-client';

import { Configuration } from '../settings/configuration';
import type { GreybelProgram } from './greybel-program';
import { ProgramDispatcher } from './dispatcher';
import { WorldService, WorldStorage } from './world';

export class NativeDaemon {
  readonly dispatcher: ProgramDispatcher;
  readonly worldStorage: WorldStorage;
  readonly #program: GreybelProgram;
  readonly #getAccess: () => DaemonAccess;
  readonly #onFailure: (failure: DaemonFailure) => void;
  #start: Promise<DaemonSession> | undefined;

  constructor(
    program: GreybelProgram,
    onFailure: (failure: DaemonFailure) => void = () => {},
    getAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port)
  ) {
    const connect = (canStartDaemon: boolean) => this.#connect(canStartDaemon);
    const createDescription = () => this.#createWorldDescription();

    this.#program = program;
    this.#getAccess = getAccess;
    this.#onFailure = onFailure;
    this.dispatcher = new ProgramDispatcher(
      connect,
      { toolchain: program.toolchainRequest },
      WorldService.createNative(connect, createDescription, () => getAccess().port)
    );
    this.worldStorage = new WorldStorage(connect, createDescription);
  }

  /** Concurrent operations share one start, so a failed start spawns one process and reports one failure. */
  #connect(canStartDaemon: boolean): Promise<DaemonSession> {
    const access = this.#getAccess();

    if (!canStartDaemon) return this.#report(DaemonConnection.open(access));
    if (this.#start !== undefined) return this.#start.then(() => DaemonConnection.open(access));

    const start = this.#report(DaemonConnection.openOrStart(access, this.#program.daemonCommand));
    const clear = () => {
      if (this.#start !== start) return;

      this.#start = undefined;
    };

    this.#start = start;
    start.then(clear, clear);

    return start;
  }

  async #report(connection: Promise<DaemonSession>): Promise<DaemonSession> {
    try {
      return await connection;
    } catch (error) {
      if (error instanceof DaemonFailure) this.#onFailure(error);

      throw error;
    }
  }

  #createWorldDescription(): WorldServiceDescription {
    const { idleTimeout, folder } = new Configuration().getSettings().world;
    const worlds = folder || process.env.GREYBEL_WORLDS || '';

    return new WorldServiceDescription({
      toolchain: this.#program.toolchainRequest,
      worlds: worlds === '' ? undefined : worlds,
      idleTimeout
    });
  }
}

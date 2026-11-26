import type { DaemonSession, ServiceUse } from 'greybel-daemon-client';
import { WorldServiceDescription } from 'greybel-runtime-client';

import type { WorldDescription, WorldHost } from '..';
import type { GreybelProgram } from '../greybel-program';

/** Settings for the world servers of this machine's daemon, which its windows and Greybel commands share. */
export interface NativeWorldSettings {
  /** Port of the daemon. */
  readonly port: number;
  /** Seconds without connections after which a world server stops; 0 never stops it. */
  readonly idleTimeout: number;
  /**
   * Folder in which world servers save the world of each seed; empty for `GREYBEL_WORLDS`, else `greybel/worlds` in
   * the data folder, as for the `greybel` commands.
   */
  readonly folder: string;
}

/**
 * The world servers of the window's debug sessions: a runtime task of the daemon uses the daemon's world server of
 * its seed, a service the daemon starts with the task ([`serviceOf`]), shared with the `greybel` commands.
 */
export class NativeWorldService implements WorldHost {
  readonly #program: GreybelProgram;
  readonly #settings: () => NativeWorldSettings;
  readonly #connect: () => Promise<DaemonSession>;
  /** The description and seed of the last world used, for reset. */
  #world: { readonly description: WorldServiceDescription; readonly seed: string } | undefined;
  #description: WorldDescription | undefined;

  /** World servers of `program`'s toolchain on the daemon `connect` connects to. */
  constructor(program: GreybelProgram, settings: () => NativeWorldSettings, connect: () => Promise<DaemonSession>) {
    this.#program = program;
    this.#settings = settings;
    this.#connect = connect;
  }

  /** The daemon's world server of `seed` for a runtime task, which connects to it with `--world`. */
  serviceOf(seed: string): ServiceUse {
    const { port, idleTimeout } = this.#settings();
    const folder = this.#settings().folder || process.env.GREYBEL_WORLDS || '';
    const description = new WorldServiceDescription({
      programFolder: this.#program.taskFolder,
      toolchain: this.#program.toolchainRequest,
      worlds: folder === '' ? undefined : folder,
      idleTimeout
    });

    this.#world = { description, seed };
    this.#description = { kind: 'shared', seed, port };

    return description.createServiceUse(seed);
  }

  describe(): WorldDescription | undefined {
    return this.#description;
  }

  /** Regenerates the world through its world server, interrupting programs running in it, also those of others. */
  async reset(): Promise<void> {
    if (this.#world === undefined) return;

    const session = await this.#connect();

    try {
      await this.#world.description.reset(session, this.#world.seed);
    } finally {
      session.close();
    }
  }

  /** The daemon's servers continue for others. */
  dispose(): void {}
}

import type { DaemonSession, ServiceUse } from 'greybel-daemon-client';
import { WorldServiceDescription } from 'greybel-runtime-client';

import type { WorldDescription, WorldHost } from '..';
import type { GreybelProgram } from '../greybel-program';

export interface NativeWorldSettings {
  readonly port: number;
  readonly idleTimeout: number;
  /** Empty uses `GREYBEL_WORLDS`, else `greybel/worlds` in the data folder. */
  readonly folder: string;
}

export class NativeWorldService implements WorldHost {
  readonly #program: GreybelProgram;
  readonly #getSettings: () => NativeWorldSettings;
  readonly #connect: () => Promise<DaemonSession>;
  #world: { readonly description: WorldServiceDescription; readonly seed: string } | undefined;
  #description: WorldDescription | undefined;

  constructor(program: GreybelProgram, getSettings: () => NativeWorldSettings, connect: () => Promise<DaemonSession>) {
    this.#program = program;
    this.#getSettings = getSettings;
    this.#connect = connect;
  }

  createServiceUse(seed: string): ServiceUse {
    const { port, idleTimeout } = this.#getSettings();
    const folder = this.#getSettings().folder || process.env.GREYBEL_WORLDS || '';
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

  /** Also interrupts the programs of other clients in the world. */
  async reset(): Promise<void> {
    if (this.#world === undefined) return;

    const session = await this.#connect();

    try {
      await this.#world.description.reset(session, this.#world.seed);
    } finally {
      session.close();
    }
  }

  /** The world servers are shared with other clients. */
  dispose(): void {}
}

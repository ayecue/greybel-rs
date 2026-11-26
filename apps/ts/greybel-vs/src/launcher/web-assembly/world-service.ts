import type { DaemonSession, ServiceUse } from 'greybel-daemon-client/web';
import { WorldServiceDescription } from 'greybel-runtime-client';

import type { WorldDescription, WorldHost } from '..';

export class WebAssemblyWorldService implements WorldHost {
  readonly #connect: () => Promise<DaemonSession>;
  readonly #description = new WorldServiceDescription({ idleTimeout: 0 });
  #seed: string | undefined;

  constructor(connect: () => Promise<DaemonSession>) {
    this.#connect = connect;
  }

  createServiceUse(seed: string): ServiceUse {
    this.#seed = seed;

    return this.#description.createServiceUse(seed);
  }

  describe(): WorldDescription | undefined {
    return this.#seed === undefined ? undefined : { kind: 'memory', seed: this.#seed };
  }

  /** Interrupts the programs running in the world. */
  async reset(): Promise<void> {
    if (this.#seed === undefined) return;

    const session = await this.#connect();

    try {
      await this.#description.reset(session, this.#seed);
    } finally {
      session.close();
    }
  }

  /** The daemon worker ends with the window. */
  dispose(): void {}
}

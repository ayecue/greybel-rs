import type { DaemonSession, ServiceUse } from 'greybel-daemon-client/web';
import { WorldServiceDescription } from 'greybel-runtime-client';

import type { WorldDescription, WorldHost } from '..';

/**
 * The world servers of the window's daemon worker, one per seed in the window's memory: a runtime task uses the
 * world server of its seed, a service the daemon starts with the task ([`serviceOf`]).
 */
export class WebAssemblyWorldService implements WorldHost {
  readonly #connect: () => Promise<DaemonSession>;
  readonly #description = new WorldServiceDescription({ idleTimeout: 0 });
  #seed: string | undefined;

  constructor(connect: () => Promise<DaemonSession>) {
    this.#connect = connect;
  }

  /** The daemon's world server of `seed` for a runtime task, which connects to it on the world channel. */
  serviceOf(seed: string): ServiceUse {
    this.#seed = seed;

    return this.#description.createServiceUse(seed);
  }

  describe(): WorldDescription | undefined {
    return this.#seed === undefined ? undefined : { kind: 'memory', seed: this.#seed };
  }

  /** Regenerates the world of the last seed through its world server, interrupting programs running in it. */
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

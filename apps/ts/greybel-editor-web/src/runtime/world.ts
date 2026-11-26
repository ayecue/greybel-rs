import type { ServiceUse } from 'greybel-daemon-client/web';
import { WorldServiceDescription } from 'greybel-runtime-client';

import type { PageDaemon } from '../daemon.js';

/** All terminals share the world server of the seed that the page's daemon runs, until it is reset. */
export class WorldService {
  readonly #daemon: PageDaemon;
  readonly #description = new WorldServiceDescription({ idleTimeout: 0 });

  #seed: string;

  constructor(seed: string, daemon: PageDaemon) {
    this.#daemon = daemon;
    this.#seed = seed;
  }

  get seed(): string {
    return this.#seed;
  }

  /** The world server of the seed for a runtime task, which connects to it on the world channel. */
  createServiceUse(): ServiceUse {
    return this.#description.createServiceUse(this.#seed);
  }

  /**
   * Generates the world of `seed` again through its world server, interrupting the programs running in it; for
   * another seed than the current one, stops the current world server and the next program runs in `seed`'s world.
   */
  async reset(seed: string): Promise<void> {
    const previous = this.#seed;

    if (seed !== previous) {
      await this.#stop(previous);
      this.#seed = seed;

      return;
    }

    const session = await this.#daemon.connect();

    try {
      await this.#description.reset(session, seed);
    } finally {
      session.close();
    }
  }

  /** Stops the world server of the seed. */
  close(): Promise<void> {
    return this.#stop(this.#seed);
  }

  async #stop(seed: string): Promise<void> {
    const session = await this.#daemon.connect();

    try {
      await this.#description.stop(session, seed);
    } finally {
      session.close();
    }
  }
}

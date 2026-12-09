import type { DaemonSession, ServiceUse } from 'greybel-daemon-client/web';
import { type WorldDescription as WorldRecord, WorldServiceDescription } from 'greybel-runtime-client';

export type WorldDescription =
  | { readonly kind: 'shared'; readonly seed: string; readonly port: number }
  | { readonly kind: 'memory'; readonly seed: string };

/** Only explicit operations start the daemon; refreshes connect to a running one. */
export type DaemonConnect = (canStartDaemon: boolean) => Promise<DaemonSession>;

export class WorldService {
  readonly #connect: DaemonConnect;
  readonly #createDescription: () => WorldServiceDescription;
  readonly #describe: (seed: string) => WorldDescription;
  #lastRun: { readonly description: WorldServiceDescription; readonly seed: string } | undefined;
  #lastWorld: WorldDescription | undefined;

  private constructor(
    connect: DaemonConnect,
    createDescription: () => WorldServiceDescription,
    describe: (seed: string) => WorldDescription
  ) {
    this.#connect = connect;
    this.#createDescription = createDescription;
    this.#describe = describe;
  }

  static createNative(
    connect: DaemonConnect,
    createDescription: () => WorldServiceDescription,
    getPort: () => number
  ): WorldService {
    return new WorldService(connect, createDescription, (seed) => ({ kind: 'shared', seed, port: getPort() }));
  }

  /** The world servers run in workers of this window and aren't saved. */
  static createWebAssembly(connect: DaemonConnect): WorldService {
    const description = new WorldServiceDescription({ idleTimeout: 0 });

    return new WorldService(
      connect,
      () => description,
      (seed) => ({ kind: 'memory', seed })
    );
  }

  get lastWorld(): WorldDescription | undefined {
    return this.#lastWorld;
  }

  createServiceUse(seed: string): ServiceUse {
    const description = this.#createDescription();

    this.#lastRun = { description, seed };
    this.#lastWorld = this.#describe(seed);

    return description.createServiceUse(seed);
  }

  /** Interrupts the programs running in the world of the last run, including those of other clients. */
  async reset(): Promise<void> {
    if (this.#lastRun === undefined) return;

    const session = await this.#connect(true);

    try {
      await this.#lastRun.description.reset(session, this.#lastRun.seed);
    } finally {
      session.close();
    }
  }
}

export class WorldStorage {
  readonly #connect: DaemonConnect;
  readonly #createDescription: () => WorldServiceDescription;

  constructor(connect: DaemonConnect, createDescription: () => WorldServiceDescription) {
    this.#connect = connect;
    this.#createDescription = createDescription;
  }

  async list(canStartDaemon: boolean): Promise<WorldRecord[]> {
    const session = await this.#connect(canStartDaemon);

    try {
      return await this.#createDescription().list(session);
    } finally {
      session.close();
    }
  }

  async delete(seed: string, stop: boolean): Promise<void> {
    const session = await this.#connect(true);

    try {
      await this.#createDescription().delete(session, seed, stop);
    } finally {
      session.close();
    }
  }
}

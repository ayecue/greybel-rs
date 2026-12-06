import type { DaemonSession, ServiceUse } from 'greybel-daemon-client/web';
import { type WorldDescription as WorldRecord, WorldServiceDescription } from 'greybel-runtime-client';

export type WorldDescription =
  | { readonly kind: 'shared'; readonly seed: string; readonly port: number }
  | { readonly kind: 'memory'; readonly seed: string };

export class WorldService {
  readonly #connect: () => Promise<DaemonSession>;
  readonly #createService: () => WorldServiceDescription;
  readonly #describe: (seed: string) => WorldDescription;
  #lastRun: { readonly service: WorldServiceDescription; readonly seed: string } | undefined;
  #lastWorld: WorldDescription | undefined;

  private constructor(
    connect: () => Promise<DaemonSession>,
    createService: () => WorldServiceDescription,
    describe: (seed: string) => WorldDescription
  ) {
    this.#connect = connect;
    this.#createService = createService;
    this.#describe = describe;
  }

  /** The daemon on `getPort()` runs the world servers for every client. */
  static createNative(
    connect: () => Promise<DaemonSession>,
    createService: () => WorldServiceDescription,
    getPort: () => number
  ): WorldService {
    return new WorldService(connect, createService, (seed) => ({ kind: 'shared', seed, port: getPort() }));
  }

  /** The world servers run in workers of this window and aren't saved. */
  static createWebAssembly(connect: () => Promise<DaemonSession>): WorldService {
    const service = new WorldServiceDescription({ idleTimeout: 0 });

    return new WorldService(
      connect,
      () => service,
      (seed) => ({ kind: 'memory', seed })
    );
  }

  get lastWorld(): WorldDescription | undefined {
    return this.#lastWorld;
  }

  createServiceUse(seed: string): ServiceUse {
    const service = this.#createService();

    this.#lastRun = { service, seed };
    this.#lastWorld = this.#describe(seed);

    return service.createServiceUse(seed);
  }

  /** Interrupts the programs running in the world of the last run, including those of other clients. */
  async reset(): Promise<void> {
    if (this.#lastRun === undefined) return;

    const session = await this.#connect();

    try {
      await this.#lastRun.service.reset(session, this.#lastRun.seed);
    } finally {
      session.close();
    }
  }
}

export class WorldStorage {
  readonly #connect: () => Promise<DaemonSession>;
  readonly #createService: () => WorldServiceDescription;

  constructor(connect: () => Promise<DaemonSession>, createService: () => WorldServiceDescription) {
    this.#connect = connect;
    this.#createService = createService;
  }

  async list(): Promise<WorldRecord[]> {
    const session = await this.#connect();

    try {
      return await this.#createService().list(session);
    } finally {
      session.close();
    }
  }

  async delete(seed: string, stop: boolean): Promise<void> {
    const session = await this.#connect();

    try {
      await this.#createService().delete(session, seed, stop);
    } finally {
      session.close();
    }
  }
}

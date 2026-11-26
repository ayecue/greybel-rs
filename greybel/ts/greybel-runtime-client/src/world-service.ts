import { ChannelError } from 'duplex-core';
import {
  ChannelRole,
  channelIdOf,
  ConnectService,
  type DaemonSession,
  RelayChannel,
  Service,
  ServiceScope,
  ServiceStopFailure,
  ServiceUse,
  Stdio,
  StopService,
  TaskDescription,
  type ToolchainRequest
} from 'greybel-daemon-client/web';

import { AdminChannel, Reset, ResetFailure } from './world-host-admin.generated.js';

/** The world protocol's name, whose channel a runtime connects to its world server on. */
const WORLD = 'greyhack-world';
/** The world-host protocol's name, whose channel resets a world server's world. */
const WORLD_HOST = 'greyhack-world-host';
/** Argument a runtime takes the endpoint of its world server with. */
const ENDPOINT_ARGUMENT = '--world';

/** Where the daemon finds the world server program, and how the servers it starts behave. */
export interface WorldServiceOptions {
  /** Folder of the `greyhack-world-server` program, or none for the daemon's own folder or worker table. */
  readonly programFolder?: string;
  /** The version of the daemon's toolchain store whose program to start, instead of `programFolder`. */
  readonly toolchain?: ToolchainRequest;
  /** Folder in which world servers save the world of each seed; none for the default of the world server. */
  readonly worlds?: string;
  /** Seconds without connections after which a shared world server stops; 0 never stops it. */
  readonly idleTimeout: number;
}

/** Why a world couldn't be reset. */
export class WorldResetFailure extends Error {}

/**
 * The world servers of a daemon, one per seed, as the Rust `greybel_runtime_client::WorldService` describes them, so
 * VS Code, the web editor and the `greybel` commands share a seed's world server: the service of a runtime task, and
 * resetting a world through the world server's world-host protocol.
 */
export class WorldServiceDescription {
  readonly #options: WorldServiceOptions;

  constructor(options: WorldServiceOptions) {
    this.#options = options;
  }

  /**
   * The service key of the world server of `seed`: `world:` and the JSON array of the seed, with the worlds folder when
   * there is one, so a server saving elsewhere isn't shared and no seed or folder text can produce another's key.
   */
  getKey(seed: string): string {
    const { worlds } = this.#options;

    return `world:${JSON.stringify(worlds === undefined ? [seed] : [seed, worlds])}`;
  }

  /** The service of the world server of `seed` for a runtime task, which connects to it with `--world`. */
  createServiceUse(seed: string): ServiceUse {
    return this.#serviceUse(seed, ServiceScope.Shared);
  }

  /** A world server of `seed` in memory for one task alone, which the daemon stops when the task ends. */
  createPrivateServiceUse(seed: string): ServiceUse {
    return this.#serviceUse(seed, ServiceScope.Task);
  }

  /** The world server task of `seed`, which the daemon starts as a service. */
  createTask(seed: string): TaskDescription {
    return new TaskDescription(this.#taskFields(seed, false));
  }

  /**
   * Regenerates the world of `seed` on the daemon of `session`, starting its server unless it runs, which interrupts
   * the programs running in it; rejects with a [`WorldResetFailure`].
   */
  async reset(session: DaemonSession, seed: string): Promise<void> {
    const key = this.getKey(seed);

    try {
      await session.channel.send(new Service({ key, ...this.#taskFields(seed, false) }));
      await session.channel.send(
        new ConnectService({
          key,
          relays: [new RelayChannel({ channel: channelIdOf(WORLD_HOST), programRole: ChannelRole.Provider })]
        })
      );
    } catch (error) {
      throw new WorldResetFailure(
        `the world server of seed "${seed}" can't be reached: ${WorldServiceDescription.#describe(error)}`
      );
    }

    const admin = new AdminChannel(session.transport);

    try {
      await admin.send(new Reset());
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ResetFailure.Persistent) {
        throw new WorldResetFailure(
          `the world server of seed "${seed}" stores its world in a database, which a reset would overwrite`
        );
      }

      throw new WorldResetFailure(
        `the world of seed "${seed}" wasn't generated again: ${WorldServiceDescription.#describe(error)}`
      );
    } finally {
      admin.close();
    }
  }

  /** Stops the world server of `seed` on the daemon of `session` when it runs; the next runtime starts it again. */
  async stop(session: DaemonSession, seed: string): Promise<void> {
    try {
      await session.channel.send(new StopService({ key: this.getKey(seed) }));
    } catch (error) {
      if (!(error instanceof ChannelError) || !(error.failure instanceof ServiceStopFailure.UnknownService))
        throw error;
    }
  }

  #serviceUse(seed: string, scope: ServiceScope): ServiceUse {
    return new ServiceUse({
      key: this.getKey(seed),
      task: new TaskDescription(this.#taskFields(seed, scope === ServiceScope.Task)),
      channel: channelIdOf(WORLD),
      endpointArgument: ENDPOINT_ARGUMENT,
      scope
    });
  }

  /** The world server task of `seed`, storing its world in memory and never stopping on its own for `isPrivate`. */
  #taskFields(seed: string, isPrivate: boolean): TaskDescription.Fields {
    const { programFolder, toolchain, worlds, idleTimeout } = this.#options;
    const args = ['--port', '0', '--seed', seed, '--idle-timeout', String(isPrivate ? 0 : idleTimeout)];

    if (isPrivate) args.push('--memory');
    else if (worlds !== undefined) args.push('--worlds', worlds);

    return {
      program: 'greyhack-world-server',
      programFolder: toolchain === undefined ? programFolder : undefined,
      toolchain,
      arguments: args,
      kind: 'world',
      title: isPrivate ? `Own world of seed "${seed}"` : `World of seed "${seed}"`,
      stdio: Stdio.Protocol,
      detached: true
    };
  }

  static #describe(error: unknown): string {
    if (error instanceof ChannelError && error.failure !== undefined) {
      const failure = error.failure as { message?: string };

      return failure.message ?? error.failure.constructor.name;
    }

    return error instanceof Error ? error.message : String(error);
  }
}

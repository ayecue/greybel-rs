import { ChannelError } from 'duplex-core';
import {
  ChannelRole,
  computeChannelId,
  ConnectService,
  type DaemonSession,
  Describe,
  List,
  RelayChannel,
  Service,
  ServiceScope,
  ServiceStopFailure,
  ServiceUse,
  Start,
  Stdio,
  Stop,
  StopService,
  TaskDescription,
  TaskEnd,
  TaskInfo,
  type ToolchainRequest
} from 'greybel-daemon-client/web';
import { JsonReader } from 'typecast-json';

import { AdminChannel, Reset, ResetFailure } from './world-host-admin.generated.js';
import { WorldListEntry } from './world-list.generated.js';

const WORLD = 'greyhack-world';
const WORLD_HOST = 'greyhack-world-host';
const ENDPOINT_ARGUMENT = '--world';

export interface WorldServiceOptions {
  /** None for the daemon's own folder or worker table. */
  readonly programFolder?: string;
  /** Instead of `programFolder`. */
  readonly toolchain?: ToolchainRequest;
  /** None for the world server's default. */
  readonly worlds?: string;
  /** 0 never stops it. */
  readonly idleTimeout: number;
}

export class WorldResetFailure extends Error {}

export class WorldAdministrationFailure extends Error {}

export class WorldActiveFailure extends WorldAdministrationFailure {}

export interface WorldDescription {
  readonly entry: WorldListEntry;
  readonly isRunning: boolean;
}

/** One per seed, shared by VS Code, the web editor and the `greybel` commands. */
export class WorldServiceDescription {
  readonly #options: WorldServiceOptions;

  constructor(options: WorldServiceOptions) {
    this.#options = options;
  }

  /**
   * `world:` plus the JSON array of the `seed` and worlds folder, so no seed or folder text can produce another's key.
   */
  getKey(seed: string): string {
    const { worlds } = this.#options;

    return `world:${JSON.stringify(worlds === undefined ? [seed] : [seed, worlds])}`;
  }

  createServiceUse(seed: string): ServiceUse {
    return this.#createScopedServiceUse(seed, ServiceScope.Shared);
  }

  /** In memory for one task alone; the daemon stops it when the task ends. */
  createPrivateServiceUse(seed: string): ServiceUse {
    return this.#createScopedServiceUse(seed, ServiceScope.Task);
  }

  createTask(seed: string): TaskDescription {
    return new TaskDescription(this.#createTaskFields(seed, false));
  }

  async list(session: DaemonSession): Promise<WorldDescription[]> {
    const tasks = await session.channel.send(new List());
    const output = await this.#runAdministration(session, ['worlds', 'list', '--json']);
    const reader = JsonReader.parse(output.trim());

    return reader.readArray().map((item) => {
      const entry = WorldListEntry.readJson(item);
      const key = this.getKey(entry.seed);

      return {
        entry,
        isRunning: tasks.some((task) => task.service === key && task.end === undefined)
      };
    });
  }

  async delete(session: DaemonSession, seed: string, stop: boolean): Promise<void> {
    const key = this.getKey(seed);
    const tasks = await session.channel.send(new List());
    const isRunning = tasks.some((task) => task.service === key && task.end === undefined);

    if (isRunning && !stop) throw new WorldActiveFailure(`the world server of seed "${seed}" is running`);
    if (isRunning) await this.stop(session, seed);

    await this.#runAdministration(session, ['worlds', 'delete', '--seed', seed]);
  }

  /** Interrupts the programs running in the world; rejects with a `WorldResetFailure`. */
  async reset(session: DaemonSession, seed: string): Promise<void> {
    const key = this.getKey(seed);

    try {
      await session.channel.send(new Service({ key, ...this.#createTaskFields(seed, false) }));
      await session.channel.send(
        new ConnectService({
          key,
          relays: [new RelayChannel({ channel: computeChannelId(WORLD_HOST), programRole: ChannelRole.Provider })]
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

  /** The next runtime starts it again. */
  async stop(session: DaemonSession, seed: string): Promise<void> {
    try {
      await session.channel.send(new StopService({ key: this.getKey(seed) }));
    } catch (error) {
      if (!(error instanceof ChannelError) || !(error.failure instanceof ServiceStopFailure.UnknownService))
        throw error;
    }
  }

  async #runAdministration(session: DaemonSession, args: readonly string[]): Promise<string> {
    const { programFolder, toolchain, worlds } = this.#options;
    const taskArguments = [...args];

    if (worlds !== undefined) taskArguments.push('--worlds', worlds);

    const task = await session.channel.send(
      new Start({
        program: 'greyhack-world-server',
        programFolder: toolchain === undefined ? programFolder : undefined,
        toolchain,
        arguments: taskArguments,
        kind: 'world-admin',
        title: 'Saved world administration',
        stdio: Stdio.Text,
        detached: false,
        services: [],
        relays: []
      })
    );
    const start = Date.now();

    for (;;) {
      const info = await session.channel.send(new Describe({ task: task.id }));

      if (info.end !== undefined) return WorldServiceDescription.#readAdministrationOutput(info);
      if (Date.now() - start >= 60_000) {
        await session.channel.send(new Stop({ task: task.id })).catch(() => undefined);

        throw new WorldAdministrationFailure('the world administration task did not end within 60 seconds');
      }

      await new Promise((resolve) => setTimeout(resolve, 20));
    }
  }

  static #readAdministrationOutput(info: TaskInfo): string {
    if (info.end instanceof TaskEnd.Exit && info.end.code === 0) return info.output ?? '';

    const message =
      info.end instanceof TaskEnd.Exit
        ? `exit code ${info.end.code ?? -1}: ${info.log.join('\n')}`
        : info.end instanceof TaskEnd.Termination
          ? info.end.reason
          : info.end instanceof TaskEnd.Failure
            ? info.end.message
            : 'the task has no exit report';

    throw new WorldAdministrationFailure(message);
  }

  #createScopedServiceUse(seed: string, scope: ServiceScope): ServiceUse {
    return new ServiceUse({
      key: this.getKey(seed),
      task: new TaskDescription(this.#createTaskFields(seed, scope === ServiceScope.Task)),
      channel: computeChannelId(WORLD),
      endpointArgument: ENDPOINT_ARGUMENT,
      scope
    });
  }

  #createTaskFields(seed: string, isPrivate: boolean): TaskDescription.Fields {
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

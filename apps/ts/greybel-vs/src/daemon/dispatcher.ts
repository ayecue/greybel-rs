import { Builds } from 'greybel-builder';
import {
  ChannelRole,
  createRelay,
  type DaemonSession,
  type RelayChannel,
  type ServiceUse,
  Start,
  Stdio,
  type ToolchainRequest
} from 'greybel-daemon-client/web';
import { Runtime } from 'greybel-runtime';

import type { WorldService } from './world';

const DOCUMENTS = 'greybel-documents';
const TERMINAL_TEXT = 'greybel-terminal-text';
const IO = 'greybel-io';

interface ProgramTask {
  readonly program: 'greybel-runtime' | 'greybel-builder';
  readonly args: readonly string[];
  readonly kind: string;
  readonly title: string;
  readonly relays: readonly RelayChannel[];
  /** The daemon starts these before the program and appends their arguments to `args`. */
  readonly services?: readonly ServiceUse[];
}

/** Without `toolchain` or `folder`, the daemon uses its own program folder or worker table. */
export interface ProgramSource {
  readonly toolchain?: ToolchainRequest;
  readonly folder?: string;
}

export class ProgramDispatcher {
  readonly world: WorldService;
  readonly #connect: () => Promise<DaemonSession>;
  readonly #source: ProgramSource;

  constructor(connect: () => Promise<DaemonSession>, source: ProgramSource, world: WorldService) {
    this.#connect = connect;
    this.#source = source;
    this.world = world;
  }

  startBuilder(): Promise<DaemonSession> {
    return this.#start({
      program: 'greybel-builder',
      args: [],
      kind: 'build',
      title: 'VS Code build',
      relays: [createRelay(Builds.channel, ChannelRole.Provider), createRelay(DOCUMENTS, ChannelRole.Client)]
    });
  }

  startRuntime(seed: string | undefined, title: string): Promise<DaemonSession> {
    return this.#start({
      program: 'greybel-runtime',
      args: [],
      services: seed === undefined ? [] : [this.world.createServiceUse(seed)],
      kind: 'run',
      title,
      relays: [
        createRelay(Runtime.channel, ChannelRole.Provider),
        createRelay(TERMINAL_TEXT, ChannelRole.Provider),
        createRelay(IO, ChannelRole.Client),
        createRelay(DOCUMENTS, ChannelRole.Client)
      ]
    });
  }

  async #start(task: ProgramTask): Promise<DaemonSession> {
    const session = await this.#connect();

    try {
      await session.channel.send(
        new Start({
          program: task.program,
          programFolder: this.#source.folder,
          toolchain: this.#source.toolchain,
          arguments: [...task.args],
          kind: task.kind,
          title: task.title,
          stdio: Stdio.Protocol,
          detached: false,
          services: [...(task.services ?? [])],
          relays: [...task.relays]
        })
      );
    } catch (error) {
      session.close();

      throw new Error(`the daemon couldn't start ${task.program}: ${ProgramDispatcher.#describeError(error)}`);
    }

    return session;
  }

  static #describeError(error: unknown): string {
    if (error instanceof Error) return error.message;

    return `${error?.constructor?.name ?? 'refusal'} ${JSON.stringify(error)}`;
  }
}

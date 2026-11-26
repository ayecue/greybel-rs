import {
  type DaemonSession,
  type RelayChannel,
  type ServiceUse,
  Start,
  Stdio,
  type ToolchainRequest
} from 'greybel-daemon-client/web';

import type { Launcher, Peer } from '.';

export interface ProgramTask {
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

export class DaemonLauncher implements Launcher {
  readonly #connect: () => Promise<DaemonSession>;
  readonly #programs: ProgramSource;
  readonly #createTask: () => ProgramTask;

  constructor(connect: () => Promise<DaemonSession>, programs: ProgramSource, createTask: () => ProgramTask) {
    this.#connect = connect;
    this.#programs = programs;
    this.#createTask = createTask;
  }

  async launch(): Promise<Peer> {
    const task = this.#createTask();
    const connection = await this.#connect();

    try {
      await connection.channel.send(
        new Start({
          program: task.program,
          programFolder: this.#programs.folder,
          toolchain: this.#programs.toolchain,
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
      connection.close();

      throw new Error(`the daemon couldn't start ${task.program}: ${DaemonLauncher.describeError(error)}`);
    }

    return { transport: connection.transport, stop: () => connection.close() };
  }

  static describeError(error: unknown): string {
    if (error instanceof Error) return error.message;

    return `${error?.constructor?.name ?? 'refusal'} ${JSON.stringify(error)}`;
  }
}

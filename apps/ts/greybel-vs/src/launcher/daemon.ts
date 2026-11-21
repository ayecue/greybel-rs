import {
  type DaemonSession,
  type RelayChannel,
  type ServiceUse,
  Start,
  Stdio,
  type ToolchainRequest
} from 'greybel-daemon-client/web';

import type { Launcher, Peer } from '.';

/** A program of the toolchain that the daemon starts: its name, arguments, how task lists show it, and its channels. */
export interface ProgramTask {
  /** The program, such as `greybel-runtime`. */
  readonly program: 'greybel-runtime' | 'greybel-builder';
  readonly args: readonly string[];
  readonly kind: string;
  readonly title: string;
  /** The program's protocol channels, which the daemon relays to the window. */
  readonly relays: readonly RelayChannel[];
  /** Services the daemon starts before the program, appending their arguments to `args`. */
  readonly services?: readonly ServiceUse[];
}

/**
 * Where the daemon finds a task's program: a version of its toolchain store, a folder, or, with neither, the daemon's
 * own program folder or table, as for a daemon worker.
 */
export interface ProgramSource {
  readonly toolchain?: ToolchainRequest;
  readonly folder?: string;
}

/**
 * Requests a program from a daemon, which starts it with the services it uses, such as the world server of a runtime's
 * seed, and relays its channels to the window, so task lists such as `greybel ps` show it: the machine's daemon, which
 * the window starts when none runs, or the window's daemon worker.
 */
export class DaemonLauncher implements Launcher {
  readonly #connect: () => Promise<DaemonSession>;
  readonly #programs: ProgramSource;
  readonly #task: () => ProgramTask;

  /** Starts the programs of `programs` in the daemon `connect` connects to. */
  constructor(connect: () => Promise<DaemonSession>, programs: ProgramSource, task: () => ProgramTask) {
    this.#connect = connect;
    this.#programs = programs;
    this.#task = task;
  }

  async launch(): Promise<Peer> {
    const task = this.#task();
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

      throw new Error(`the daemon couldn't start ${task.program}: ${DaemonLauncher.describe(error)}`);
    }

    return { transport: connection.transport, stop: () => connection.close() };
  }

  /** A daemon refusal, such as `UnknownProgram { program: … }`, as text. */
  static describe(error: unknown): string {
    if (error instanceof Error) return error.message;

    return `${error?.constructor?.name ?? 'refusal'} ${JSON.stringify(error)}`;
  }
}

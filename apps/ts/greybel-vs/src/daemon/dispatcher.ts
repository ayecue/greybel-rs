import { Builds } from 'greybel-builder';
import {
  ChannelRole,
  ControlledTask,
  createRelay,
  type RelayChannel,
  type ServiceUse,
  Start,
  Stdio,
  type ToolchainRequest
} from 'greybel-daemon-client/web';
import { Runtime } from 'greybel-runtime';

import { Doctor } from '../doctor/doctor.client.generated';

import type { DaemonConnect, WorldService } from './world';

const DOCUMENTS = 'greybel-documents';
const TERMINAL_TEXT = 'greybel-terminal-text';
const IO = 'greybel-io';

interface ProgramTask {
  readonly program: 'greybel-runtime' | 'greybel-builder' | 'greybel-doctor';
  readonly args: readonly string[];
  readonly kind: string;
  readonly title: string;
  readonly relays: readonly RelayChannel[];
  /** The daemon starts these before the program and appends their arguments to `args`. */
  readonly services?: readonly ServiceUse[];
}

/** Without `toolchain`, the native daemon starts its own version's programs and the WebAssembly daemon its workers. */
export interface ProgramSource {
  readonly toolchain?: ToolchainRequest;
}

export class ProgramDispatcher {
  readonly world: WorldService;
  readonly #connect: DaemonConnect;
  readonly #source: ProgramSource;

  constructor(connect: DaemonConnect, source: ProgramSource, world: WorldService) {
    this.#connect = connect;
    this.#source = source;
    this.world = world;
  }

  startBuilder(canStartDaemon = true): Promise<ControlledTask> {
    return this.#start(canStartDaemon, {
      program: 'greybel-builder',
      args: [],
      kind: 'build',
      title: 'VS Code build',
      relays: [createRelay(Builds.channel, ChannelRole.Provider), createRelay(DOCUMENTS, ChannelRole.Client)]
    });
  }

  /** Native only: the WebAssembly daemon has no doctor. */
  startDoctor(canStartDaemon = true): Promise<ControlledTask> {
    return this.#start(canStartDaemon, {
      program: 'greybel-doctor',
      args: [],
      kind: 'doctor',
      title: 'VS Code doctor',
      relays: [createRelay(Doctor.channel, ChannelRole.Provider)]
    });
  }

  startRuntime(seed: string | undefined, title: string): Promise<ControlledTask> {
    return this.#start(true, {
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

  async #start(canStartDaemon: boolean, task: ProgramTask): Promise<ControlledTask> {
    const session = await this.#connect(canStartDaemon);

    try {
      return await ControlledTask.start(
        session,
        new Start({
          program: task.program,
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
  }

  static #describeError(error: unknown): string {
    if (error instanceof Error) return error.message;

    return `${error?.constructor?.name ?? 'refusal'} ${JSON.stringify(error)}`;
  }
}

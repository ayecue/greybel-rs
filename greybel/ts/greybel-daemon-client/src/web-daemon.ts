import { Transport } from 'duplex-core';
import { MessageTargetDriver, type WorkerLike } from 'duplex-driver-worker';

import { DaemonSession } from './session.js';

/**
 * Starts the worker of a program of the daemon, such as `greybel-runtime`, once it can respond. The daemon's host then
 * posts the worker's parameters, `{ greybelParameters }`, and its ports.
 */
export type ProgramWorkerFactory = (program: string) => WorkerLike | Promise<WorkerLike>;

/** What the daemon worker posts on the launcher port. */
type LauncherRequest =
  | {
      readonly type: 'launch';
      readonly task: number;
      readonly program: string;
      readonly parameters: Record<string, string>;
      readonly channels: Uint32Array;
    }
  | { readonly type: 'connect'; readonly task: number }
  | { readonly type: 'terminate'; readonly task: number };

/**
 * The host of a daemon worker (`greybel-daemon-web`): it starts, connects and terminates the workers of the daemon's
 * tasks as the daemon requests, as a machine's operating system does for the native daemon, and opens client
 * connections to the daemon ([`connect`]).
 */
export class WebDaemon {
  readonly #daemon: WorkerLike;
  readonly #launcher: MessagePort;
  readonly #startWorker: ProgramWorkerFactory;
  /** The workers of the running tasks, once started. */
  readonly #workers = new Map<number, Promise<WorkerLike>>();

  /**
   * Hosts `daemon`, a started greybel-daemon-web worker, whose tasks start the programs of `programs` in workers of
   * `startWorker`.
   */
  constructor(daemon: WorkerLike, programs: readonly string[], startWorker: ProgramWorkerFactory) {
    this.#daemon = daemon;
    this.#startWorker = startWorker;

    const { port1, port2 } = new MessageChannel();

    this.#launcher = port1;
    port1.onmessage = (event: MessageEvent<LauncherRequest>) => this.#handle(event.data, [...event.ports]);
    port1.start();
    daemon.postMessage({ greybelLauncher: [...programs] }, [port2]);
  }

  /** Opens a connection to the daemon. */
  connect(): Promise<DaemonSession> {
    const { port1, port2 } = new MessageChannel();

    this.#daemon.postMessage(new Uint32Array(), [port2]);

    return DaemonSession.open(new Transport(new MessageTargetDriver(port1)), '', "the page's daemon", () =>
      port1.close()
    );
  }

  /** Terminates the daemon and the workers of its tasks. */
  dispose(): void {
    for (const worker of this.#workers.values()) void worker.then((program) => program.terminate());

    this.#workers.clear();
    this.#launcher.close();
    this.#daemon.terminate();
  }

  #handle(request: LauncherRequest, ports: MessagePort[]): void {
    switch (request.type) {
      case 'launch':
        this.#launch(request.task, request.program, request.parameters, request.channels, ports);
        break;
      case 'connect':
        void this.#workers.get(request.task)?.then((worker) => worker.postMessage(new Uint32Array(), ports));
        break;
      case 'terminate':
        void this.#workers.get(request.task)?.then((worker) => worker.terminate());
        this.#end(request.task);
        break;
    }
  }

  /**
   * Starts the worker for `task`, sends `parameters` for `WorkerParameterTable`, then sends its own port and one port per
   * channel, as `WorkerHost` does.
   */
  #launch(
    task: number,
    program: string,
    parameters: Record<string, string>,
    channels: Uint32Array,
    ports: MessagePort[]
  ): void {
    const worker = Promise.resolve()
      .then(() => this.#startWorker(program))
      .then((programWorker) => {
        programWorker.addEventListener('error', () => {
          programWorker.terminate();
          this.#end(task, `the worker of ${program} failed`);
        });
        programWorker.postMessage({ greybelParameters: parameters });
        programWorker.postMessage(channels, ports);

        return programWorker;
      });

    this.#workers.set(task, worker);
    worker.catch((error: unknown) => this.#end(task, error instanceof Error ? error.message : String(error)));
  }

  #end(task: number, message?: string): void {
    if (!this.#workers.delete(task) && message === undefined) return;

    this.#launcher.postMessage(message === undefined ? { type: 'end', task } : { type: 'end', task, message });
  }
}

import {
  type DaemonSession,
  type RelayChannel,
  type ServiceUse,
  Start,
  Stdio,
  WebDaemon
} from 'greybel-daemon-client/web';
import builderScript from 'greybel-builder-web/dist/index.js?url';
import builderWasm from 'greybel-builder-web/dist/greybel-builder-web.wasm?url';
import daemonScript from 'greybel-daemon-web/dist/index.js?url';
import daemonWasm from 'greybel-daemon-web/dist/greybel-daemon-web.wasm?url';
import runtimeScript from 'greybel-runtime-web/dist/index.js?url';
import runtimeWasm from 'greybel-runtime-web/dist/greybel-runtime-web.wasm?url';
import worldScript from 'greyhack-world-operations-web/dist/index.js?url';
import worldWasm from 'greyhack-world-operations-web/dist/greyhack-world-operations-web.wasm?url';

import type { WasmLoader, WasmPart } from './wasm.js';

/** The worker of each program the page's daemon starts, and the part of the page it loads for. */
const PROGRAMS: Readonly<Record<string, { readonly part: WasmPart; readonly script: string; readonly wasm: string }>> =
  {
    'greybel-runtime': { part: 'runtime', script: runtimeScript, wasm: runtimeWasm },
    'greybel-builder': { part: 'transformer', script: builderScript, wasm: builderWasm },
    'greyhack-world-server': { part: 'world', script: worldScript, wasm: worldWasm }
  };

/** A program of the page's daemon: its name, how task lists show it, its channels and the services it uses. */
export interface ProgramTask {
  readonly program: 'greybel-runtime' | 'greybel-builder';
  readonly kind: string;
  readonly title: string;
  readonly relays: readonly RelayChannel[];
  readonly services?: readonly ServiceUse[];
}

/**
 * The page's daemon, in a worker, as VS Code for the Web runs it: it starts the runtimes, builders and world servers
 * of the page as workers and relays their channels to the connection that started them.
 */
export class PageDaemon {
  readonly #daemon: Promise<WebDaemon>;

  /** Downloads the programs' modules with the daemon's, so a task starts once its own module is compiled. */
  constructor(wasm: WasmLoader) {
    for (const { part, wasm: url } of Object.values(PROGRAMS)) void wasm.load(part, url);

    this.#daemon = wasm.startWorker('daemon', daemonScript, daemonWasm).then(
      (worker) =>
        new WebDaemon(worker, Object.keys(PROGRAMS), (program) => {
          const { part, script, wasm: url } = PROGRAMS[program]!;

          return wasm.startWorker(part, new URL(script, globalThis.location.href), url);
        })
    );
  }

  async connect(): Promise<DaemonSession> {
    return (await this.#daemon).connect();
  }

  /** Starts `task` on a connection of its own, whose channels are the program's; closing it ends the program. */
  async start(task: ProgramTask): Promise<DaemonSession> {
    const session = await this.connect();

    try {
      await session.channel.send(
        new Start({
          program: task.program,
          arguments: [],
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

      throw error;
    }

    return session;
  }
}

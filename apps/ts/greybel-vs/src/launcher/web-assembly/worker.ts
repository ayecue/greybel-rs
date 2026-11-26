import { WorkerHost, type WorkerHostOptions, type WorkerLike } from 'duplex-driver-worker';
import { Uri } from 'vscode';
import { serveWasm } from 'wasm-host/worker';

import type { Launcher, Peer } from '..';

/** The host posts `{ greybelParameters }` before the ports, as the web daemon does. */
export interface WorkerFactory {
  start(script: Uri, wasm: Uri): WorkerLike;
}

export class BrowserWorkerFactory implements WorkerFactory {
  start(script: Uri, wasm: Uri): WorkerLike {
    const worker = new Worker(script.toString(true));

    serveWasm(worker, wasm.toString(true));

    return worker;
  }
}

export class WorkerLauncher implements Launcher {
  readonly #extensionUri: Uri;
  readonly #name: string;
  readonly #factory: WorkerFactory;
  readonly #options: WorkerHostOptions;

  constructor(extensionUri: Uri, name: string, factory: WorkerFactory, options: WorkerHostOptions = {}) {
    this.#extensionUri = extensionUri;
    this.#name = name;
    this.#factory = factory;
    this.#options = options;
  }

  start(): WorkerLike {
    return this.#factory.start(this.#getDistUri(`${this.#name}.js`), this.#getDistUri(`${this.#name}.wasm`));
  }

  launch(): Peer {
    const worker = this.start();

    worker.postMessage({ greybelParameters: {} });

    const host = new WorkerHost(worker, {}, this.#options);

    return {
      transport: host.transport,
      stop: () => host.close()
    };
  }

  #getDistUri(file: string): Uri {
    return Uri.joinPath(this.#extensionUri, 'dist', file);
  }
}

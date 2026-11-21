import { WorkerHost, type WorkerHostOptions, type WorkerLike } from 'duplex-driver-worker';
import { Uri } from 'vscode';
import { serveWasm } from 'wasm-host/worker';

import type { Launcher, Peer } from '..';

/**
 * Starts a worker script of dist/ and supplies its WebAssembly. Its host then posts the worker's parameters,
 * `{ greybelParameters }`, before its ports, as the web daemon does.
 */
export interface WorkerFactory {
  /** Starts `script` and supplies `wasm`. */
  start(script: Uri, wasm: Uri): WorkerLike;
}

/** Starts web workers, which VS Code for the Web runs. */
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

  /** Runs dist/`name`.js of the extension at `extensionUri` in workers of `factory`. */
  constructor(extensionUri: Uri, name: string, factory: WorkerFactory, options: WorkerHostOptions = {}) {
    this.#extensionUri = extensionUri;
    this.#name = name;
    this.#factory = factory;
    this.#options = options;
  }

  /** Starts dist/`name`.js and supplies `name`.wasm. */
  start(): WorkerLike {
    return this.#factory.start(this.#getDistUri(`${this.#name}.js`), this.#getDistUri(`${this.#name}.wasm`));
  }

  /** Starts the worker with no parameters and connects to it. */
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

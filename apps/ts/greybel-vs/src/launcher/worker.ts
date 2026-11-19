import { WorkerHost, type WorkerHostOptions, type WorkerLike } from 'duplex-driver-worker';
import { Uri } from 'vscode';
import { serveWasm } from 'wasm-host/worker';

import type { Launcher, Peer } from '../launcher';

/** Starts a worker script of dist/ and supplies its WebAssembly. */
export interface WorkerFactory {
  /** Starts `script` with `parameters` in its URL query and supplies `wasm`. */
  start(script: Uri, wasm: Uri, parameters: Record<string, string>): WorkerLike;
}

/** Starts web workers, which VS Code for the Web runs. */
export class BrowserWorkerFactory implements WorkerFactory {
  start(script: Uri, wasm: Uri, parameters: Record<string, string>): WorkerLike {
    const query = new URLSearchParams(parameters).toString();
    const worker = new Worker(`${script.toString(true)}${query === '' ? '' : `?${query}`}`);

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

  /** Starts dist/`name`.js with `parameters` in its URL query and supplies `name`.wasm. */
  start(parameters: Record<string, string> = {}): WorkerLike {
    return this.#factory.start(
      this.#getDistUri(`${this.#name}.js`),
      this.#getDistUri(`${this.#name}.wasm`),
      parameters
    );
  }

  launch(): Peer {
    const host = new WorkerHost(this.start(), {}, this.#options);

    return {
      transport: host.transport,
      stop: () => host.close()
    };
  }

  #getDistUri(file: string): Uri {
    return Uri.joinPath(this.#extensionUri, 'dist', file);
  }
}

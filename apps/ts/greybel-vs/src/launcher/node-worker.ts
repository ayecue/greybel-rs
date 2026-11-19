import { pathToFileURL } from 'url';
import * as workerThreads from 'worker_threads';

import type { WorkerEventType, WorkerLike } from 'duplex-driver-worker';
import { workspace, Uri } from 'vscode';
import { serveWasm } from 'wasm-host/worker';

import type { WorkerFactory } from './worker';
import type { NodeWorkerData } from './node-worker-scope';

/** A worker_threads worker that runs a web worker script in the scope dist/node-worker-scope.js provides. */
class NodeWorker implements WorkerLike {
  readonly #worker: workerThreads.Worker;
  readonly #handlers = new Map<WorkerEventType, Map<(event: Event) => void, (value: unknown) => void>>();

  constructor(scope: string, data: NodeWorkerData) {
    this.#worker = new workerThreads.Worker(scope, { workerData: data });
  }

  postMessage(message: unknown, transfer: Transferable[] = []): void {
    this.#worker.postMessage(message, transfer as unknown as workerThreads.TransferListItem[]);
  }

  addEventListener(type: WorkerEventType, listener: (event: Event) => void): void {
    const handler = (value: unknown) =>
      listener(type === 'error' ? new Event('error') : new MessageEvent(type, { data: value }));
    const handlers = this.#handlers.get(type) ?? new Map<(event: Event) => void, (value: unknown) => void>();

    handlers.set(listener, handler);
    this.#handlers.set(type, handlers);
    this.#worker.on(type, handler);
  }

  removeEventListener(type: WorkerEventType, listener: (event: Event) => void): void {
    const handler = this.#handlers.get(type)?.get(listener);

    if (handler === undefined) return;
    this.#handlers.get(type)!.delete(listener);
    this.#worker.off(type, handler);
  }

  terminate(): void {
    void this.#worker.terminate();
  }
}

/**
 * Starts web worker scripts in worker_threads when native programs are unavailable. Caches compiled WebAssembly
 * modules across workers.
 */
export class NodeWorkerFactory implements WorkerFactory {
  readonly #scope: string;
  readonly #modules = new Map<string, Promise<WebAssembly.Module>>();

  /** `scope` is dist/node-worker-scope.js. */
  constructor(scope: Uri) {
    this.#scope = scope.fsPath;
  }

  start(script: Uri, wasm: Uri, parameters: Record<string, string>): WorkerLike {
    const location = pathToFileURL(script.fsPath);

    location.search = new URLSearchParams(parameters).toString();

    const worker = new NodeWorker(this.#scope, { script: script.fsPath, href: location.href });

    serveWasm(worker, this.#compile(wasm));

    return worker;
  }

  #compile(wasm: Uri): Promise<WebAssembly.Module> {
    let module = this.#modules.get(wasm.fsPath);

    if (module === undefined) {
      module = Promise.resolve(workspace.fs.readFile(wasm)).then((bytes) =>
        WebAssembly.compile(bytes as Uint8Array<ArrayBuffer>)
      );
      this.#modules.set(wasm.fsPath, module);
    }

    return module;
  }
}

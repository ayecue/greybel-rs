import { World } from 'greyhack-world-operations';
import type { Uri } from 'vscode';

import type { LanguageServerHost, ProgramSuite } from '../launcher';
import { RuntimePeerLauncher } from './runtime';
import { WorkerLauncher, type WorkerFactory } from './worker';
import { WorldWorker } from './world-worker';

/**
 * WebAssembly builder and runtime programs with an unsaved per-window world. Used by VS Code for the Web and when
 * desktop native programs cannot execute.
 */
export class WebAssemblyProgramSuite implements ProgramSuite {
  readonly languageServer: LanguageServerHost;
  readonly builder: WorkerLauncher;
  readonly runtime: RuntimePeerLauncher<MessagePort>;
  readonly world: WorldWorker;

  /** `languageServer` must run lsp-web in workers created by `workers`. */
  constructor(extensionUri: Uri, workers: WorkerFactory, languageServer: LanguageServerHost) {
    this.languageServer = languageServer;
    this.builder = new WorkerLauncher(extensionUri, 'builder-web', workers);
    this.world = new WorldWorker(extensionUri, workers);
    this.runtime = new RuntimePeerLauncher(this.world, (port) =>
      new WorkerLauncher(
        extensionUri,
        'runtime-web',
        workers,
        port === undefined ? {} : { ports: [{ protocol: World, port }] }
      ).launch()
    );
  }

  dispose(): void {
    this.world.dispose();
    this.languageServer.dispose();
  }
}

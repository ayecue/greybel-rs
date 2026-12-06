import { WebDaemon } from 'greybel-daemon-client/web';
import type { Disposable, Uri } from 'vscode';

import { ProgramDispatcher } from '../dispatcher';
import { WorldService } from '../world';
import { type WorkerFactory, WorkerScript } from './worker';

const PROGRAM_SCRIPTS: Readonly<Record<string, string>> = {
  'greybel-runtime': 'runtime-web',
  'greybel-builder': 'builder-web',
  'greyhack-world-server': 'world-web'
};

/** Runs the daemon and its programs in workers of this window. */
export class WebAssemblyDaemon implements Disposable {
  readonly dispatcher: ProgramDispatcher;
  readonly #daemon: WebDaemon;

  constructor(extensionUri: Uri, workers: WorkerFactory) {
    const connect = () => this.#daemon.connect();

    this.#daemon = new WebDaemon(
      new WorkerScript(extensionUri, 'daemon-web', workers).start(),
      Object.keys(PROGRAM_SCRIPTS),
      (program) => new WorkerScript(extensionUri, PROGRAM_SCRIPTS[program]!, workers).start()
    );
    this.dispatcher = new ProgramDispatcher(connect, {}, WorldService.createWebAssembly(connect));
  }

  dispose(): void {
    this.#daemon.dispose();
  }
}

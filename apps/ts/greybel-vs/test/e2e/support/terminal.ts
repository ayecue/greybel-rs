import * as vscode from 'vscode';
import { TerminalChannel } from 'greyhack-terminal-text';

import type { Peer } from '../../../src/launcher';
import { NodeWorkerFactory } from '../../../src/launcher/node-worker';
import { ProcessLauncher } from '../../../src/launcher/process';
import { BrowserWorkerFactory, WorkerLauncher } from '../../../src/launcher/worker';
import { TerminalPage } from '../../../src/runtime/terminal-page';
import { RUNS_WEB_ASSEMBLY } from './programs';
import { extensionUnderTest } from './webview';

export class RecordedTerminal {
  readonly page: TerminalPage;
  readonly written: string[] = [];
  readonly #peer: Peer;

  constructor() {
    const { extensionUri } = extensionUnderTest();

    if (vscode.env.uiKind === vscode.UIKind.Web) {
      this.#peer = new WorkerLauncher(extensionUri, 'runtime-web', new BrowserWorkerFactory()).launch();
    } else if (RUNS_WEB_ASSEMBLY) {
      const scope = vscode.Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js');

      this.#peer = new WorkerLauncher(extensionUri, 'runtime-web', new NodeWorkerFactory(scope)).launch();
    } else {
      this.#peer = new ProcessLauncher(extensionUri, 'greybel-runtime').launch();
    }

    this.page = new TerminalPage(new TerminalChannel(this.#peer.transport), { show: () => undefined });
    this.page.terminal.outputEmitter.event((data) => this.written.push(data));
  }

  async sent(data: string): Promise<void> {
    while (!this.written.join('').includes(data)) await new Promise((resolve) => setTimeout(resolve, 50));
  }

  dispose(): void {
    this.page.terminal.dispose();
    this.#peer.stop();
  }
}

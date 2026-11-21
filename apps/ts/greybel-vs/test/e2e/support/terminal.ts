import * as vscode from 'vscode';
import { TerminalChannel } from 'greyhack-terminal-text';

import type { Peer } from '../../../src/launcher';
import { NodeWorkerFactory } from '../../../src/launcher/web-assembly/node-worker';
import { GreybelProgram } from '../../../src/launcher/greybel-program';
import { NativeProgramSuite } from '../../../src/launcher/native/program-suite';
import { BrowserWorkerFactory, WorkerLauncher } from '../../../src/launcher/web-assembly/worker';
import { TerminalPage } from '../../../src/runtime/terminal-page';
import { RUNS_WEB_ASSEMBLY } from './programs';
import { extensionUnderTest } from './webview';

export class RecordedTerminal {
  readonly page: TerminalPage;
  readonly written: string[] = [];
  readonly #peer: Peer;
  readonly #programs: NativeProgramSuite | undefined;

  private constructor(peer: Peer, programs: NativeProgramSuite | undefined) {
    this.#peer = peer;
    this.#programs = programs;
    this.page = new TerminalPage(new TerminalChannel(this.#peer.transport), { show: () => undefined });
    this.page.terminal.outputEmitter.event((data) => this.written.push(data));
  }

  /** A terminal of a runtime: on a machine one the daemon starts, else a worker. */
  static async start(): Promise<RecordedTerminal> {
    const { extensionUri } = extensionUnderTest();

    if (vscode.env.uiKind === vscode.UIKind.Web) {
      return new RecordedTerminal(
        new WorkerLauncher(extensionUri, 'runtime-web', new BrowserWorkerFactory()).launch(),
        undefined
      );
    }

    if (RUNS_WEB_ASSEMBLY) {
      const scope = vscode.Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js');

      return new RecordedTerminal(
        new WorkerLauncher(extensionUri, 'runtime-web', new NodeWorkerFactory(scope)).launch(),
        undefined
      );
    }

    const programs = new NativeProgramSuite(extensionUri, GreybelProgram.ofExtension(extensionUri));

    return new RecordedTerminal(await programs.runtime.launch(undefined), programs);
  }

  async sent(data: string): Promise<void> {
    while (!this.written.join('').includes(data)) await new Promise((resolve) => setTimeout(resolve, 50));
  }

  dispose(): void {
    this.page.terminal.dispose();
    this.#peer.stop();
    this.#programs?.dispose();
  }
}

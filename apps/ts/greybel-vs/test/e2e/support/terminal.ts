import * as vscode from 'vscode';
import type { DaemonSession } from 'greybel-daemon-client/web';
import { Project } from 'greybel-project';
import { EditorRouter, type Exit } from 'greybel-runtime';
import { URI } from 'vscode-uri';

import { GreybelProgram } from '../../../src/daemon/greybel-program';
import { NativeDaemon } from '../../../src/daemon/native';
import { WebAssemblyDaemon } from '../../../src/daemon/web-assembly/host';
import { NodeWorkerFactory } from '../../../src/daemon/web-assembly/node-worker';
import { BrowserWorkerFactory } from '../../../src/daemon/web-assembly/worker';
import { RuntimeConnection } from '../../../src/runtime/connection';
import type { TerminalPage } from '../../../src/runtime/terminal-page';
import { RUNS_WEB_ASSEMBLY } from './programs';
import { extensionUnderTest } from './webview';

const SEED = 'terminal-test';

export class RecordedTerminal {
  readonly page: TerminalPage;
  readonly output: string[] = [];
  readonly #connection: RuntimeConnection;
  readonly #daemon: WebAssemblyDaemon | undefined;

  private constructor(session: DaemonSession, daemon: WebAssemblyDaemon | undefined) {
    this.#daemon = daemon;
    this.#connection = new RuntimeConnection(session, new (class extends EditorRouter {})(), { show: () => undefined });
    this.page = this.#connection.page;
    this.page.terminal.outputEmitter.event((data) => this.output.push(data));
  }

  static async start(): Promise<RecordedTerminal> {
    const { extensionUri } = extensionUnderTest();

    if (vscode.env.uiKind === vscode.UIKind.Web) {
      return RecordedTerminal.#startInWorkers(new WebAssemblyDaemon(extensionUri, new BrowserWorkerFactory()));
    }

    if (RUNS_WEB_ASSEMBLY) {
      const scope = vscode.Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js');

      return RecordedTerminal.#startInWorkers(new WebAssemblyDaemon(extensionUri, new NodeWorkerFactory(scope)));
    }

    const { dispatcher } = new NativeDaemon(GreybelProgram.createForExtension(extensionUri));

    return new RecordedTerminal(await dispatcher.startRuntime(SEED, 'Terminal test'), undefined);
  }

  static async #startInWorkers(daemon: WebAssemblyDaemon): Promise<RecordedTerminal> {
    return new RecordedTerminal(await daemon.dispatcher.startRuntime(SEED, 'Terminal test'), daemon);
  }

  async awaitOutput(data: string): Promise<void> {
    while (!this.output.join('').includes(data)) await new Promise((resolve) => setTimeout(resolve, 50));
  }

  async run(program: vscode.Uri): Promise<Exit> {
    const folder = vscode.workspace.getWorkspaceFolder(program)!.uri;
    const project = await Project.open(URI.from(program), {
      folder: URI.from(folder),
      read: async () => undefined
    });

    return this.#connection.runtime.send(project.createLaunch(URI.from(program), project.createEnvironment()));
  }

  type(text: string): Promise<void> {
    return new Promise((resolve) => {
      let input = '';
      const listener = this.page.terminal.onInput((chunk) => {
        input += chunk;
        if (input.length < text.length) return;
        listener.dispose();
        resolve();
      });

      this.page.terminal.terminal.sendText(text, false);
    });
  }

  dispose(): void {
    this.page.terminal.dispose();
    this.#connection.close();
    this.#daemon?.dispose();
  }
}

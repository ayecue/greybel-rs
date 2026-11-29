import * as vscode from 'vscode';
import { Project } from 'greybel-project';
import { EditorRouter, type Exit } from 'greybel-runtime';
import { URI } from 'vscode-uri';

import type { Peer, ProgramSuite } from '../../../src/launcher';
import { NodeWorkerFactory } from '../../../src/launcher/web-assembly/node-worker';
import { GreybelProgram } from '../../../src/launcher/greybel-program';
import { NativeProgramSuite } from '../../../src/launcher/native/program-suite';
import { WebAssemblyProgramSuite } from '../../../src/launcher/web-assembly/program-suite';
import { BrowserWorkerFactory } from '../../../src/launcher/web-assembly/worker';
import { RuntimeConnection } from '../../../src/runtime/connection';
import type { TerminalPage } from '../../../src/runtime/terminal-page';
import { RUNS_WEB_ASSEMBLY } from './programs';
import { extensionUnderTest } from './webview';

/** A seed for the world service, so programs can run; the terminal tests don't depend on its content. */
const SEED = 'terminal-test';

export class RecordedTerminal {
  readonly page: TerminalPage;
  readonly written: string[] = [];
  readonly #connection: RuntimeConnection;
  readonly #programs: ProgramSuite;

  private constructor(peer: Peer, programs: ProgramSuite) {
    this.#programs = programs;
    this.#connection = new RuntimeConnection(peer, new (class extends EditorRouter {})(), { show: () => undefined });
    this.page = this.#connection.page;
    this.page.terminal.outputEmitter.event((data) => this.written.push(data));
  }

  static async start(): Promise<RecordedTerminal> {
    const programs = RecordedTerminal.#createProgramSuite();

    return new RecordedTerminal(await programs.runtime.launch(SEED, 'Terminal test'), programs);
  }

  static #createProgramSuite(): ProgramSuite {
    const { extensionUri } = extensionUnderTest();
    const languageServer = {
      start: () => Promise.reject(new Error('the terminal tests start no language server')),
      dispose: () => undefined
    };

    if (vscode.env.uiKind === vscode.UIKind.Web) {
      return new WebAssemblyProgramSuite(extensionUri, new BrowserWorkerFactory(), languageServer);
    }

    if (RUNS_WEB_ASSEMBLY) {
      const scope = vscode.Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js');

      return new WebAssemblyProgramSuite(extensionUri, new NodeWorkerFactory(scope), languageServer);
    }

    return new NativeProgramSuite(extensionUri, GreybelProgram.createForExtension(extensionUri));
  }

  async sent(data: string): Promise<void> {
    while (!this.written.join('').includes(data)) await new Promise((resolve) => setTimeout(resolve, 50));
  }

  async run(program: vscode.Uri): Promise<Exit> {
    const folder = vscode.workspace.getWorkspaceFolder(program)!.uri;
    const project = await Project.open(URI.from(program), {
      folder: URI.from(folder),
      read: async () => undefined
    });

    return this.#connection.runtime.send(project.createLaunch(URI.from(program), project.createEnvironment()));
  }

  /** Types into VS Code's terminal and returns once the terminal handed all of it to the page. */
  type(text: string): Promise<void> {
    return new Promise((resolve) => {
      let received = '';
      const listener = this.page.terminal.onInput((input) => {
        received += input;
        if (received.length < text.length) return;
        listener.dispose();
        resolve();
      });

      this.page.terminal.terminal.sendText(text, false);
    });
  }

  dispose(): void {
    this.page.terminal.dispose();
    this.#connection.close();
    this.#programs.dispose();
  }
}

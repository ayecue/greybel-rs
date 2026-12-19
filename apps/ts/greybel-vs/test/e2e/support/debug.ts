import * as vscode from 'vscode';

import { findDirtyNewDocuments } from './workspace';

const TYPE = 'greyscript';

export const PROGRAM = 'debug/main.src';

export const LOOP = 'debug/loop.src';

export interface Stop {
  readonly reason: string;
  readonly threadId: number;
}

export class DebugRecorder {
  readonly stops: Stop[] = [];

  readonly logs: string[] = [];
  readonly #unread: Stop[] = [];
  #session: vscode.DebugSession | undefined;
  #stopResolve: ((stop: Stop) => void) | undefined;
  #endResolve: (() => void) | undefined;
  #ended = false;
  readonly #disposables: vscode.Disposable[] = [];

  constructor() {
    this.#disposables.push(
      vscode.debug.registerDebugAdapterTrackerFactory(TYPE, {
        createDebugAdapterTracker: (session) => {
          this.#session = session;

          return {
            onDidSendMessage: (message: {
              type: string;
              event?: string;
              body?: Stop & { category?: string; output?: string };
            }) => {
              if (message.type !== 'event') return;
              if (message.event === 'output' && message.body?.category === 'console' && message.body.output) {
                this.logs.push(message.body.output.trimEnd());
              }

              if (message.event === 'stopped' && message.body) {
                this.stops.push(message.body);

                const resolve = this.#stopResolve;

                this.#stopResolve = undefined;
                if (resolve) resolve(message.body);
                else this.#unread.push(message.body);
              }

              if (message.event !== 'terminated') return;
              this.#ended = true;
              this.#endResolve?.();
            }
          };
        }
      })
    );
  }

  async start(program: vscode.Uri, debug: boolean, profile = false, manifestProfile?: string): Promise<void> {
    const newDocuments = findDirtyNewDocuments();

    if (newDocuments.length > 0) {
      throw new Error(
        `debug.saveBeforeStart would prompt to save ${newDocuments.map((document) => document.uri.toString()).join(', ')}; a test did not close it`
      );
    }

    const isStarted = await vscode.debug.startDebugging(
      vscode.workspace.getWorkspaceFolder(program),
      {
        type: TYPE,
        name: 'test',
        request: 'launch',
        program: program.scheme === 'file' ? program.fsPath : program.toString(),
        noDebug: !debug,
        profile,
        manifestProfile
      },
      { noDebug: !debug }
    );

    if (!isStarted) throw new Error("the debug session didn't start");
  }

  session(): vscode.DebugSession {
    if (!this.#session) throw new Error('no debug session started');

    return this.#session;
  }

  awaitStop(): Promise<Stop> {
    const unread = this.#unread.shift();

    if (unread) return Promise.resolve(unread);

    return new Promise((resolve) => {
      this.#stopResolve = resolve;
    });
  }

  awaitEnd(): Promise<void> {
    if (this.#ended) return Promise.resolve();

    return new Promise((resolve) => {
      this.#endResolve = resolve;
    });
  }

  dispose(): void {
    for (const disposable of this.#disposables) disposable.dispose();
  }
}

import vscode from 'vscode';

import { BuildFailureReporter } from '../builder/error-message';
import type { BuilderTaskRunner } from '../builder/task-runner';
import { Configuration } from '../settings/configuration';
import { StatusReportText } from '../setup/report-text';
import type { SetupTool } from '../setup/tool';
import type { GameSession, GameState } from './messages';

export class GameMonitor implements vscode.Disposable {
  readonly #tool: SetupTool;
  readonly #tasks: BuilderTaskRunner;
  readonly #failureReporter = new BuildFailureReporter();
  readonly #changes = new vscode.EventEmitter<void>();
  #state: GameState;
  #refresh: Promise<void> | undefined;
  #hasRefreshRequest = false;
  #sessionCheck: Promise<void> | undefined;

  readonly onDidChange = this.#changes.event;

  constructor(tool: SetupTool, tasks: BuilderTaskRunner) {
    this.#tool = tool;
    this.#tasks = tasks;
    this.#state = {
      installText: null,
      installFailure: null,
      session: null,
      sessionFailure: null,
      port: new Configuration().getSettings().createIngame.port,
      isCheckActive: false
    };
  }

  get state(): GameState {
    return this.#state;
  }

  refresh(): Promise<void> {
    if (this.#refresh !== undefined) {
      this.#hasRefreshRequest = true;

      return this.#refresh;
    }

    this.#refresh = this.#read().finally(() => {
      this.#refresh = undefined;
      if (!this.#hasRefreshRequest) return;

      this.#hasRefreshRequest = false;
      void this.refresh();
    });

    return this.#refresh;
  }

  refreshSession(): Promise<void> {
    this.#sessionCheck ??= this.#readSession().finally(() => {
      this.#sessionCheck = undefined;
    });

    return this.#sessionCheck;
  }

  dispose(): void {
    this.#changes.dispose();
  }

  async #read(): Promise<void> {
    this.#update({ isCheckActive: true });

    const [installResult] = await Promise.allSettled([this.#tool.readStatus(), this.refreshSession()]);

    this.#update({
      installText: installResult.status === 'fulfilled' ? StatusReportText.write(installResult.value) : null,
      installFailure: installResult.status === 'rejected' ? GameMonitor.#describeError(installResult.reason) : null,
      isCheckActive: false
    });
  }

  async #readSession(): Promise<void> {
    const port = new Configuration().getSettings().createIngame.port;
    const [sessionResult] = await Promise.allSettled([this.#tasks.checkGame(port)]);
    const sessionState: Partial<GameState> = {
      port,
      session:
        sessionResult.status === 'fulfilled'
          ? ({
              hookVersion: sessionResult.value.hookVersion,
              targetHookVersion: sessionResult.value.targetHookVersion,
              gameVersion: sessionResult.value.gameVersion,
              hasPlayer: sessionResult.value.hasPlayer,
              isSinglePlayer: sessionResult.value.isSinglePlayer
            } satisfies GameSession)
          : null,
      sessionFailure: sessionResult.status === 'rejected' ? this.#failureReporter.describe(sessionResult.reason) : null
    };

    if (GameMonitor.#isSame(sessionState, this.#state)) return;
    this.#update(sessionState);
  }

  static #isSame(changes: Partial<GameState>, state: GameState): boolean {
    return JSON.stringify({ ...state, ...changes }) === JSON.stringify(state);
  }

  #update(changes: Partial<GameState>): void {
    this.#state = { ...this.#state, ...changes };
    this.#changes.fire();
  }

  static #describeError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}

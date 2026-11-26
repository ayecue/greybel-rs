import vscode from 'vscode';

import { BuildFailureReporter } from '../builder/error-message';
import type { BuilderTaskRunner } from '../builder/task-runner';
import { Configuration } from '../settings';
import { StatusReportText } from '../setup/report-text';
import type { SetupTool } from '../setup/tool';
import type { GameSession, GameState } from './messages';

/** Reads Grey Hack's installation with greyhack-setup and requests the running game's state from the message hook. */
export class GameMonitor implements vscode.Disposable {
  readonly #tool: SetupTool;
  readonly #tasks: BuilderTaskRunner;
  readonly #errors = new BuildFailureReporter();
  readonly #changes = new vscode.EventEmitter<void>();
  #state: GameState;
  #refresh: Promise<void> | undefined;
  #isRefreshRequested = false;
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

  /** Reads the installation and the running game again; a request during a refresh runs once it has ended. */
  refresh(): Promise<void> {
    if (this.#refresh !== undefined) {
      this.#isRefreshRequested = true;

      return this.#refresh;
    }

    this.#refresh = this.#read().finally(() => {
      this.#refresh = undefined;
      if (!this.#isRefreshRequested) return;

      this.#isRefreshRequested = false;
      void this.refresh();
    });

    return this.#refresh;
  }

  /** Requests the running game's state again, unless a check of it is running. */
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

    const [install] = await Promise.allSettled([this.#tool.status(), this.refreshSession()]);

    this.#update({
      installText: install.status === 'fulfilled' ? StatusReportText.write(install.value) : null,
      installFailure: install.status === 'rejected' ? GameMonitor.#describe(install.reason) : null,
      isCheckActive: false
    });
  }

  async #readSession(): Promise<void> {
    const port = new Configuration().getSettings().createIngame.port;
    const [session] = await Promise.allSettled([this.#tasks.checkGame(port)]);
    const sessionState: Partial<GameState> = {
      port,
      session:
        session.status === 'fulfilled'
          ? ({
              hookVersion: session.value.hookVersion,
              targetHookVersion: session.value.targetHookVersion,
              gameVersion: session.value.gameVersion,
              hasPlayer: session.value.hasPlayer,
              isSinglePlayer: session.value.isSinglePlayer
            } satisfies GameSession)
          : null,
      sessionFailure: session.status === 'rejected' ? this.#errors.describe(session.reason) : null
    };

    if (GameMonitor.#isSame(sessionState, this.#state)) return;
    this.#update(sessionState);
  }

  /** Whether `changes` match `state`, so a repeated check that found nothing new doesn't redraw the view. */
  static #isSame(changes: Partial<GameState>, state: GameState): boolean {
    return JSON.stringify({ ...state, ...changes }) === JSON.stringify(state);
  }

  #update(changes: Partial<GameState>): void {
    this.#state = { ...this.#state, ...changes };
    this.#changes.fire();
  }

  static #describe(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}

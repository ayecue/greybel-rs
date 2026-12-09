import vscode from 'vscode';
import { DaemonFailure } from 'greybel-daemon-client/web';

import { BuildFailureReporter } from '../../../builder/error-message';
import type { BuilderTaskRunner } from '../../../builder/task-runner';
import { Configuration } from '../../../settings/configuration';
import { StatusReportText } from '../../../setup/report-text';
import type { SetupTool } from '../../../setup/tool';
import type { GameSession, GameState } from '../../messages';

export class GameMonitor implements vscode.Disposable {
  readonly #tool: SetupTool;
  readonly #tasks: BuilderTaskRunner;
  readonly #failureReporter = new BuildFailureReporter();
  readonly #changes = new vscode.EventEmitter<void>();
  #state: GameState;
  #refresh: Promise<void> | undefined;
  /** Whether the queued refresh starts the daemon. */
  #refreshRequest: boolean | undefined;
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
      isCheckActive: false,
      isDaemonAbsent: false
    };
  }

  get state(): GameState {
    return this.#state;
  }

  /** Only a refresh the user requests starts the daemon. */
  refresh(canStartDaemon: boolean): Promise<void> {
    if (this.#refresh !== undefined) {
      this.#refreshRequest = (this.#refreshRequest ?? false) || canStartDaemon;

      return this.#refresh;
    }

    this.#refresh = this.#read(canStartDaemon).finally(() => {
      const request = this.#refreshRequest;

      this.#refresh = undefined;
      this.#refreshRequest = undefined;
      if (request === undefined) return;

      void this.refresh(request);
    });

    return this.#refresh;
  }

  refreshSession(canStartDaemon = false): Promise<void> {
    this.#sessionCheck ??= this.#readSession(canStartDaemon).finally(() => {
      this.#sessionCheck = undefined;
    });

    return this.#sessionCheck;
  }

  dispose(): void {
    this.#changes.dispose();
  }

  async #read(canStartDaemon: boolean): Promise<void> {
    this.#update({ isCheckActive: true });

    const [installResult] = await Promise.allSettled([
      this.#tool.readStatus(undefined, canStartDaemon),
      this.refreshSession(canStartDaemon)
    ]);
    const isDaemonAbsent =
      !canStartDaemon && installResult.status === 'rejected' && GameMonitor.#isAbsence(installResult.reason);

    this.#update({
      installText: installResult.status === 'fulfilled' ? StatusReportText.write(installResult.value) : null,
      installFailure:
        installResult.status === 'rejected' && !isDaemonAbsent
          ? GameMonitor.#describeError(installResult.reason)
          : null,
      isCheckActive: false,
      isDaemonAbsent
    });
  }

  async #readSession(canStartDaemon: boolean): Promise<void> {
    const port = new Configuration().getSettings().createIngame.port;
    const [sessionResult] = await Promise.allSettled([this.#tasks.checkGame(port, canStartDaemon)]);
    const isDaemonAbsent =
      !canStartDaemon && sessionResult.status === 'rejected' && GameMonitor.#isAbsence(sessionResult.reason);
    // A daemon that another operation started can now read the installation.
    const isInstallUnread =
      this.#state.isDaemonAbsent && !isDaemonAbsent && this.#state.installText === null && !this.#state.isCheckActive;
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
      sessionFailure:
        sessionResult.status === 'rejected' && !isDaemonAbsent
          ? this.#failureReporter.describe(sessionResult.reason)
          : null,
      isDaemonAbsent
    };

    if (isInstallUnread) void this.refresh(false);
    if (GameMonitor.#isSame(sessionState, this.#state)) return;
    this.#update(sessionState);
  }

  static #isAbsence(error: unknown): boolean {
    return error instanceof DaemonFailure && error.isAbsent;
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

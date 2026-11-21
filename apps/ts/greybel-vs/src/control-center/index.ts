import vscode, { type Uri } from 'vscode';

import type { BuilderTaskRunner } from '../builder/task-runner';
import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import type { WorldHost } from '../launcher';
import { SECTION } from '../settings';
import type { PageRequest, PanelEvent } from '../setup/messages';
import { GameSetupOffer } from '../setup/offer';
import type { SetupTool } from '../setup/tool';
import { GameMonitor } from './game-monitor';
import type { ActionCommand, ControlCenterEvent, ControlCenterRequest, ControlCenterState } from './messages';
import { createControlCenterPage } from './page';

/** The extension side of the setup the control center shows. */
export interface SetupHost {
  receive(request: PageRequest): Promise<void>;
}

/** Grey Hack access for the control center: the setup tool and host factory, or the reason Grey Hack is unavailable. */
export type GameAccess =
  | { readonly tool: SetupTool; readonly createSetup: (post: (event: PanelEvent) => void) => SetupHost }
  | { readonly unavailability: string };

const ACTIONS: readonly ActionCommand[] = [
  'greybel.buildRootFile',
  'greybel.import',
  'greybel.debug.runRootFile',
  'greybel.debug.debugRootFile',
  'greybel.api',
  'greybel.preview',
  'greybel.share',
  'greybel.selectProfile',
  'greybel.resetWorld',
  'greybel.createManifest'
];

/**
 * The Greybel side bar view: running and past jobs, Grey Hack's installation and running game with the setup, the
 * simulated world, and buttons for the extension's commands.
 */
export class ControlCenter extends Feature implements vscode.WebviewViewProvider {
  static readonly VIEW = 'greybel.controlCenter';
  /** How often the running game is checked while the view is visible, also while VS Code isn't focused. */
  static readonly SESSION_INTERVAL = 5000;

  readonly #extensionUri: Uri;
  readonly #jobs: JobList;
  readonly #world: WorldHost;
  readonly #access: GameAccess;
  readonly #monitor: GameMonitor | undefined;
  #view: vscode.WebviewView | undefined;
  #setup: SetupHost | undefined;
  #isSetupRequested = false;
  /** Whether the page of the view listens for messages, after it sent `ready`. */
  #isPageReady = false;
  #activeCount = 0;
  #sessionTimer: ReturnType<typeof setInterval> | undefined;

  constructor(extensionUri: Uri, jobs: JobList, world: WorldHost, tasks: BuilderTaskRunner, access: GameAccess) {
    super();
    this.#extensionUri = extensionUri;
    this.#jobs = jobs;
    this.#world = world;
    this.#access = access;
    this.#monitor = 'tool' in access ? new GameMonitor(access.tool, tasks) : undefined;

    this.own(
      vscode.window.registerWebviewViewProvider(ControlCenter.VIEW, this, {
        webviewOptions: { retainContextWhenHidden: true }
      }),
      jobs.onDidChange(() => this.#onJobChange()),
      vscode.window.onDidChangeWindowState((state) => {
        if (!state.focused || !this.#view?.visible) return;

        void this.#monitor?.refresh();
      }),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (!event.affectsConfiguration(`${SECTION}.createIngame.port`)) return;

        void this.#monitor?.refresh();
      })
    );

    if (this.#monitor === undefined) return;

    this.own(
      this.#monitor,
      { dispose: () => this.#stopSessionChecks() },
      this.#monitor.onDidChange(() => this.#publish()),
      vscode.commands.registerCommand(GameSetupOffer.COMMAND, () => this.openSetup())
    );
  }

  resolveWebviewView(view: vscode.WebviewView): void {
    this.#view = view;
    this.#isPageReady = false;
    view.webview.options = {
      enableScripts: true,
      localResourceRoots: [vscode.Uri.joinPath(this.#extensionUri, 'dist')]
    };
    view.webview.html = createControlCenterPage(view.webview, this.#extensionUri);
    view.webview.onDidReceiveMessage((request: ControlCenterRequest) => this.#receive(request));
    view.onDidChangeVisibility(() => {
      this.#updateSessionChecks();
      if (!view.visible) return;

      void this.#monitor?.refresh();
    });
    view.onDidDispose(() => {
      if (this.#view !== view) return;

      this.#view = undefined;
      this.#isPageReady = false;
      this.#updateSessionChecks();
    });
    this.#updateSessionChecks();
  }

  /** Checks the running game every `SESSION_INTERVAL` while the view is visible. */
  #updateSessionChecks(): void {
    if (this.#monitor === undefined || this.#view?.visible !== true) {
      this.#stopSessionChecks();

      return;
    }

    const monitor = this.#monitor;

    this.#sessionTimer ??= setInterval(() => void monitor.refreshSession(), ControlCenter.SESSION_INTERVAL);
  }

  #stopSessionChecks(): void {
    clearInterval(this.#sessionTimer);
    this.#sessionTimer = undefined;
  }

  /** Reveals the view with the setup open. */
  async openSetup(): Promise<void> {
    this.#isSetupRequested = true;
    await vscode.commands.executeCommand(`${ControlCenter.VIEW}.focus`);
    this.#flushSetupRequest();
  }

  async #receive(request: ControlCenterRequest): Promise<void> {
    switch (request.type) {
      case 'ready':
        this.#isPageReady = true;
        this.#publish();
        this.#flushSetupRequest();
        void this.#monitor?.refresh();
        break;
      case 'refresh':
        await this.#monitor?.refresh();
        break;
      case 'cancelJob':
        this.#jobs.cancel(request.id);
        break;
      case 'clearHistory':
        this.#jobs.clearHistory();
        break;
      case 'run':
        if (ACTIONS.includes(request.command)) await vscode.commands.executeCommand(request.command);
        break;
      case 'setup':
        await this.#receiveSetup(request.request);
        break;
    }
  }

  async #receiveSetup(request: PageRequest): Promise<void> {
    if (!('tool' in this.#access)) return;

    this.#setup ??= this.#access.createSetup((event) => {
      this.#post({ type: 'setup', event });
      if (event.type !== 'completion') return;

      void this.#monitor?.refresh();
    });
    await this.#setup.receive(request);
  }

  #flushSetupRequest(): void {
    if (!this.#isSetupRequested || !this.#isPageReady) return;

    this.#isSetupRequested = false;
    this.#post({ type: 'openSetup' });
  }

  #onJobChange(): void {
    const activeCount = this.#jobs.records.filter((record) => record.outcome === undefined).length;

    if (activeCount < this.#activeCount) void this.#monitor?.refresh();
    this.#activeCount = activeCount;
    this.#publish();
  }

  #publish(): void {
    const state: ControlCenterState = {
      jobs: this.#jobs.records,
      game: this.#monitor?.state ?? null,
      gameUnavailability: 'unavailability' in this.#access ? this.#access.unavailability : null,
      world: this.#world.describe() ?? null,
      actions: 'tool' in this.#access ? ACTIONS : ACTIONS.filter((command) => command !== 'greybel.import')
    };

    this.#post({ type: 'state', state });
  }

  #post(event: ControlCenterEvent): void {
    void this.#view?.webview.postMessage(event);
  }
}

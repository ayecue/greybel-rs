import vscode, { type Uri } from 'vscode';

import type { BuilderTaskRunner } from '../builder/task-runner';
import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import type { WorldService, WorldStorage } from '../daemon/world';
import { SECTION } from '../settings/configuration';
import type { PageRequest, PanelEvent } from '../setup/messages';
import { GameSetupOffer } from '../setup/offer';
import type { SetupTool } from '../setup/tool';
import { GameMonitor } from './game-monitor';
import type {
  ActionCommand,
  ControlCenterEvent,
  ControlCenterRequest,
  ControlCenterState,
  WorldStorageEntry
} from './messages';
import { createControlCenterPage } from './page';
import { LibraryUri } from '../language-server/library-uri';

export interface SetupHost {
  receive(request: PageRequest): Promise<void>;
}

export type GameAccess =
  | { readonly tool: SetupTool; readonly createSetup: (post: (event: PanelEvent) => void) => SetupHost }
  | { readonly unavailability: string };

const ACTIONS: readonly ActionCommand[] = [
  'greybel.buildRootFile',
  'greybel.import',
  'greybel.debug.runRootFile',
  'greybel.debug.debugRootFile',
  'greybel.debug.runWithProfiling',
  'greybel.api',
  'greybel.preview',
  'greybel.share',
  'greybel.selectProfile',
  'greybel.resetWorld',
  'greybel.createManifest'
];

export class ControlCenter extends Feature implements vscode.WebviewViewProvider {
  static readonly VIEW = 'greybel.controlCenter';
  static readonly SESSION_INTERVAL = 5000;

  readonly #extensionUri: Uri;
  readonly #jobs: JobList;
  readonly #world: WorldService;
  readonly #worldStorage: WorldStorage | undefined;
  readonly #access: GameAccess;
  readonly #monitor: GameMonitor | undefined;
  #view: vscode.WebviewView | undefined;
  #setup: SetupHost | undefined;
  #hasSetupRequest = false;
  #isPageReady = false;
  #activeCount = 0;
  #worldEntries: readonly WorldStorageEntry[] | null = null;
  #sessionTimer: ReturnType<typeof setInterval> | undefined;

  constructor(
    extensionUri: Uri,
    jobs: JobList,
    world: WorldService,
    worldStorage: WorldStorage | undefined,
    tasks: BuilderTaskRunner,
    access: GameAccess
  ) {
    super();
    this.#extensionUri = extensionUri;
    this.#jobs = jobs;
    this.#world = world;
    this.#worldStorage = worldStorage;
    this.#access = access;
    this.#monitor = 'tool' in access ? new GameMonitor(access.tool, tasks) : undefined;

    this.register(
      vscode.window.registerWebviewViewProvider(ControlCenter.VIEW, this, {
        webviewOptions: { retainContextWhenHidden: true }
      }),
      jobs.onDidChange(() => this.#onJobChange()),
      vscode.commands.registerCommand('greybel.rerunJob', (id: number) => this.rerun(id)),
      vscode.commands.registerCommand('greybel.profiler.showProfile', (id: number) => this.showProfile(id)),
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

    this.register(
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
      void this.refreshWorlds();
    });
    view.onDidDispose(() => {
      if (this.#view !== view) return;

      this.#view = undefined;
      this.#isPageReady = false;
      this.#updateSessionChecks();
    });
    this.#updateSessionChecks();
  }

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

  async refreshWorlds(): Promise<void> {
    if (this.#worldStorage === undefined) return;

    try {
      const worlds = await this.#worldStorage.list();

      this.#worldEntries = worlds.map(({ entry, isRunning }) => ({
        seed: entry.seed,
        file: entry.file,
        size: entry.size.toString(),
        created: entry.created,
        lastUsed: entry.lastUsed,
        isReadable: entry.isReadable,
        isRunning
      }));
      this.#publish();
    } catch (error) {
      void vscode.window.showErrorMessage(
        `Saved worlds couldn't be listed: ${error instanceof Error ? error.message : String(error)}`
      );
    }
  }

  async openSetup(): Promise<void> {
    this.#hasSetupRequest = true;
    await vscode.commands.executeCommand(`${ControlCenter.VIEW}.focus`);
    this.#flushSetupRequest();
  }

  async rerun(id: number): Promise<void> {
    const rerun = this.#jobs.records.find((record) => record.id === id)?.rerun;

    if (rerun === undefined) return;

    if (rerun.kind === 'build') {
      await vscode.commands.executeCommand('greybel.buildAgain', rerun);

      return;
    }

    const folder = vscode.workspace.workspaceFolders?.find((item) => item.uri.toString() === rerun.folder);

    if (rerun.folder !== undefined && folder === undefined) {
      void vscode.window.showErrorMessage('The workspace folder of this run is no longer open.');

      return;
    }

    await vscode.debug.startDebugging(folder, rerun.configuration, {
      noDebug: rerun.configuration.noDebug ?? false
    });
  }

  async showProfile(id: number): Promise<void> {
    await vscode.commands.executeCommand(`${ControlCenter.VIEW}.focus`);
    this.#post({ type: 'showProfile', id });
  }

  async #openSource(location: { uri: string; line: number; character: number }): Promise<void> {
    const document = await vscode.workspace.openTextDocument(LibraryUri.parseProtocol(location.uri));
    const position = new vscode.Position(Math.max(0, location.line - 1), Math.max(0, location.character - 1));

    await vscode.window.showTextDocument(document, { selection: new vscode.Range(position, position) });
  }

  async #receive(request: ControlCenterRequest): Promise<void> {
    switch (request.type) {
      case 'ready':
        this.#isPageReady = true;
        this.#publish();
        this.#flushSetupRequest();
        void this.#monitor?.refresh();
        void this.refreshWorlds();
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
      case 'rerunJob':
        await this.rerun(request.id);
        break;
      case 'openSource':
        await this.#openSource(request.location);
        break;
      case 'openOutput':
        await vscode.commands.executeCommand('greybel.preview', request.sourceId);
        break;
      case 'deleteWorld':
        await this.#deleteWorld(request.seed, request.isRunning);
        break;
      case 'run':
        if (ACTIONS.includes(request.command)) await vscode.commands.executeCommand(request.command);
        break;
      case 'setup':
        await this.#receiveSetup(request.request);
        break;
    }
  }

  async deleteWorld(seed: string, stop: boolean): Promise<void> {
    if (this.#worldStorage === undefined) return;

    await this.#worldStorage.delete(seed, stop);
    await this.refreshWorlds();
  }

  async #deleteWorld(seed: string, isRunning: boolean): Promise<void> {
    const interruptionText = isRunning ? ' Programs running in it will stop.' : '';
    const choice = await vscode.window.showWarningMessage(
      `Delete the saved world of seed "${seed}"?${interruptionText}`,
      { modal: true },
      'Delete'
    );

    if (choice !== 'Delete') return;

    try {
      await this.deleteWorld(seed, isRunning);
    } catch (error) {
      void vscode.window.showErrorMessage(
        `The saved world wasn't deleted: ${error instanceof Error ? error.message : String(error)}`
      );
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
    if (!this.#hasSetupRequest || !this.#isPageReady) return;

    this.#hasSetupRequest = false;
    this.#post({ type: 'openSetup' });
  }

  #onJobChange(): void {
    const activeCount = this.#jobs.records.filter((record) => record.outcome === undefined).length;

    if (activeCount < this.#activeCount) void this.#monitor?.refresh();
    this.#activeCount = activeCount;
    this.#publish();
  }

  get state(): ControlCenterState {
    return {
      jobs: this.#jobs.records,
      game: this.#monitor?.state ?? null,
      gameUnavailability: 'unavailability' in this.#access ? this.#access.unavailability : null,
      world: this.#world.lastWorld ?? null,
      worldEntries: this.#worldEntries,
      actions: 'tool' in this.#access ? ACTIONS : ACTIONS.filter((command) => command !== 'greybel.import')
    };
  }

  #publish(): void {
    this.#post({ type: 'state', state: this.state });
  }

  #post(event: ControlCenterEvent): void {
    void this.#view?.webview.postMessage(event);
  }
}

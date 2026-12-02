import vscode, { Uri } from 'vscode';
import { Transport } from 'duplex-core';
import { MessageTargetDriver } from 'duplex-driver-worker';
import { Output } from 'greybel-io-web';
import { OutputBatch, ProgramChannel } from 'greybel-io-web/program';
import type { TerminalArea } from 'greybel-runtime';

import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import {
  EditorChannel,
  EditorRouter,
  LineLimits,
  ReadFrame,
  SetLineLimits,
  ShowSources,
  Source,
  type FrameDescription,
  type ResizeTerminal,
  type SelectSource
} from './editor.generated';
import { createPreviewPage } from './page';
import type { TerminalLineLimits } from '../project';
import { type PreviewSource, PreviewSourceList, type SourceListObserver } from './source-list';
import { WebviewTarget } from '../webview/target';

export class Preview extends Feature implements SourceListObserver {
  /** How long a launch waits for an open preview's first measurement before the runtime's default size. */
  static readonly SIZE_WAIT = 2000;

  readonly #extensionUri: Uri;
  readonly #jobs: JobList;
  readonly #sources: PreviewSourceList;
  #panel: vscode.WebviewPanel | null = null;
  #channel: ProgramChannel | null = null;
  #page: EditorChannel | null = null;
  #visibleSource: PreviewSource | null = null;
  #terminalSize: TerminalArea.Fields | undefined;
  readonly #resizeEmitter = new vscode.EventEmitter<TerminalArea.Fields>();
  /** The text area was measured at a new size. */
  readonly onDidResizeTerminal = this.#resizeEmitter.event;

  constructor(extensionUri: Uri, jobs: JobList) {
    super();
    this.#extensionUri = extensionUri;
    this.#jobs = jobs;
    this.#sources = new PreviewSourceList(
      this,
      Math.max(0, ...jobs.records.map((record) => record.outputSource ?? 0)) + 1
    );
    this.own(
      vscode.commands.registerCommand('greybel.preview', (sourceId?: number) => this.open(sourceId)),
      { dispose: () => this.#panel?.dispose() },
      this.#resizeEmitter
    );
  }

  open(sourceId?: number): void {
    if (sourceId !== undefined && this.#sources.currentSource?.id !== sourceId && !this.#sources.select(sourceId)) {
      const job = this.#jobs.records.find((record) => record.outputSource === sourceId);

      if (job?.output !== undefined) this.#sources.restore(sourceId, job.output);
    }

    if (this.#panel) {
      this.#panel.reveal(vscode.ViewColumn.Beside, true);

      return;
    }

    const panel = vscode.window.createWebviewPanel(
      'greyHackOutputPreview',
      'Grey Hack Output Preview',
      {
        viewColumn: vscode.ViewColumn.Beside,
        preserveFocus: true
      },
      {
        enableScripts: true,
        localResourceRoots: [this.#extensionUri],
        retainContextWhenHidden: true
      }
    );

    panel.webview.html = createPreviewPage(panel.webview, this.#extensionUri);

    const transport = new Transport(new MessageTargetDriver(new WebviewTarget(panel.webview)));
    const channel = new ProgramChannel(transport);
    const pageChannel = new EditorChannel(transport).use(new PageRequestRouter(this));

    this.#panel = panel;
    this.#channel = channel;
    this.#page = pageChannel;
    this.#showCurrentSource();

    panel.onDidDispose(() => {
      pageChannel.close();
      channel.close();
      this.#panel = null;
      this.#channel = null;
      this.#page = null;
      this.#terminalSize = undefined;
    });
  }

  get sources(): readonly PreviewSource[] {
    return this.#sources.sources;
  }

  /** The text area's last measured size; `undefined` before an open preview measures it. */
  getTerminalSize(): TerminalArea.Fields | undefined {
    return this.#terminalSize;
  }

  /**
   * The measured size, waiting up to {@link Preview.SIZE_WAIT} ms for an open preview to measure its text area;
   * `undefined` without one, so the runtime uses its default size instead of an unmeasured one.
   */
  async waitForTerminalSize(): Promise<TerminalArea.Fields | undefined> {
    if (this.#terminalSize !== undefined || this.#panel === null) return this.#terminalSize;

    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        listener.dispose();
        resolve(this.#terminalSize);
      }, Preview.SIZE_WAIT);
      const listener = this.onDidResizeTerminal((size) => {
        clearTimeout(timer);
        listener.dispose();
        resolve(size);
      });
    });
  }

  /** Draws the page's current screen and describes that drawing. */
  async readFrame(): Promise<FrameDescription> {
    if (this.#page === null) throw new Error('the preview is not open');

    return this.#page.send(new ReadFrame());
  }

  /** The page measured its terminal's text area at a new size. */
  resizeTerminal(size: TerminalArea.Fields): void {
    this.#terminalSize = size;
    this.#resizeEmitter.fire(size);
  }

  selectSource(id: number): void {
    this.#sources.select(id);
  }

  createSource(name: string, lineLimits: TerminalLineLimits | undefined): PreviewSource {
    return this.#sources.create(name, lineLimits);
  }

  handleEntries(source: PreviewSource, entries: Output[]): void {
    this.#jobs.storeOutput(source.id, source.store());
    if (source !== this.#visibleSource) return;
    this.#channel?.send(new OutputBatch({ entries }));
  }

  handleChange(): void {
    if (this.#sources.currentSource !== this.#visibleSource) this.#showCurrentSource();
    else this.#showSources();
  }

  #showCurrentSource(): void {
    const source = this.#sources.currentSource;

    this.#visibleSource = source;

    const limits = source?.lineLimits;

    void this.#page?.send(new SetLineLimits({ limits: limits === undefined ? undefined : new LineLimits(limits) }));
    this.#showSources();
    this.#channel?.send(new OutputBatch({ entries: [new Output.Clear(), ...(source?.entries ?? [])] }));
  }

  #showSources(): void {
    const sources = this.#sources.sources.map(
      (source) => new Source({ id: source.id, label: source.label, isActive: source.isActive })
    );

    void this.#page?.send(new ShowSources({ sources, currentSource: this.#sources.currentSource?.id }));
  }
}

class PageRequestRouter extends EditorRouter {
  readonly #preview: Preview;

  constructor(preview: Preview) {
    super();
    this.#preview = preview;
  }

  override handleResizeTerminal(message: ResizeTerminal): void {
    this.#preview.resizeTerminal({ width: message.width, height: message.height });
  }

  override handleSelectSource(message: SelectSource): void {
    this.#preview.selectSource(message.id);
  }
}

import vscode, { Uri } from 'vscode';
import { MessageTargetDriver } from 'duplex-driver-worker';
import { Output } from 'greybel-io-web';
import { OutputBatch, ProgramChannel } from 'greybel-io-web/program';

import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import { createPreviewPage } from './page';
import type { PreviewEvent, PreviewRequest, SourceDescription } from './messages';
import type { TerminalLineLimits } from '../project';
import { type PreviewSource, PreviewSourceList, type SourceListObserver } from './source-list';
import { WebviewTarget } from '../webview/target';

export class Preview extends Feature implements SourceListObserver {
  readonly #extensionUri: Uri;
  readonly #jobs: JobList;
  readonly #sources: PreviewSourceList;
  #panel: vscode.WebviewPanel | null = null;
  #channel: ProgramChannel | null = null;
  #visibleSource: PreviewSource | null = null;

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
      { dispose: () => this.#panel?.dispose() }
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

    const channel = new ProgramChannel(new MessageTargetDriver(new WebviewTarget(panel.webview)));
    const requests = panel.webview.onDidReceiveMessage((request: PreviewRequest) => this.#receiveRequest(request));

    this.#panel = panel;
    this.#channel = channel;
    this.#showCurrentSource();

    panel.onDidDispose(() => {
      requests.dispose();
      channel.close();
      this.#panel = null;
      this.#channel = null;
    });
  }

  get sources(): readonly PreviewSource[] {
    return this.#sources.sources;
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
    else this.#postSources();
  }

  #receiveRequest(request: PreviewRequest): void {
    if (request.type !== 'selectSource') return;
    this.#sources.select(request.id);
  }

  #showCurrentSource(): void {
    const source = this.#sources.currentSource;

    this.#visibleSource = source;
    this.#post({ type: 'lineLimits', lineLimits: source?.lineLimits ?? null });
    this.#postSources();
    this.#channel?.send(new OutputBatch({ entries: [new Output.Clear(), ...(source?.entries ?? [])] }));
  }

  #postSources(): void {
    const sources = this.#sources.sources.map((source): SourceDescription => ({
      id: source.id,
      label: source.label,
      isActive: source.isActive
    }));

    this.#post({ type: 'sources', sources, currentSourceId: this.#sources.currentSource?.id ?? null });
  }

  #post(event: PreviewEvent): void {
    void this.#panel?.webview.postMessage(event);
  }
}

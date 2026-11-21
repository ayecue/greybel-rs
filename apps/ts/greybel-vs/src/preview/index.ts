import vscode, { Uri } from 'vscode';
import { MessageTargetDriver } from 'duplex-driver-worker';
import { Output } from 'greybel-io-web';
import { OutputBatch, ProgramChannel } from 'greybel-io-web/program';

import { Feature } from '../feature';
import { createPreviewPage } from './page';
import type { PreviewEvent, PreviewRequest, SourceDescription } from './messages';
import type { TerminalLineLimits } from '../project';
import { type PreviewSource, PreviewSourceList, type SourceListObserver } from './source-list';
import { WebviewTarget } from '../webview/target';

/**
 * The output preview: Grey Hack's terminal showing one source, by default the newest run or debug session; the
 * title selects another while several are stored.
 */
export class Preview extends Feature implements SourceListObserver {
  readonly #extensionUri: Uri;
  readonly #sources = new PreviewSourceList(this);
  #panel: vscode.WebviewPanel | null = null;
  #channel: ProgramChannel | null = null;
  /** The source the terminal shows, to replace its content when the selection changes. */
  #visibleSource: PreviewSource | null = null;

  constructor(extensionUri: Uri) {
    super();
    this.#extensionUri = extensionUri;
    this.own(
      vscode.commands.registerCommand('greybel.preview', () => this.open()),
      { dispose: () => this.#panel?.dispose() }
    );
  }

  open(): void {
    if (this.#panel) return;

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
    this.#showCurrent();

    panel.onDidDispose(() => {
      requests.dispose();
      channel.close();
      this.#panel = null;
      this.#channel = null;
    });
  }

  /** Adds the source of a run or debug session of `name` and shows it. */
  createSource(name: string, lineLimits: TerminalLineLimits | undefined): PreviewSource {
    return this.#sources.create(name, lineLimits);
  }

  onEntries(source: PreviewSource, entries: Output[]): void {
    if (source !== this.#visibleSource) return;
    this.#channel?.send(new OutputBatch({ entries }));
  }

  onChange(): void {
    if (this.#sources.current !== this.#visibleSource) this.#showCurrent();
    else this.#postSources();
  }

  #receiveRequest(request: PreviewRequest): void {
    if (request.type !== 'selectSource') return;
    this.#sources.select(request.id);
  }

  /** Replaces the terminal's content with the current source's output. */
  #showCurrent(): void {
    const source = this.#sources.current;

    this.#visibleSource = source;
    this.#post({ type: 'lineLimits', lineLimits: source?.lineLimits ?? null });
    this.#postSources();
    this.#channel?.send(new OutputBatch({ entries: [new Output.Clear(), ...(source?.entries ?? [])] }));
  }

  #postSources(): void {
    const sources = this.#sources.sources.map((source): SourceDescription => ({
      id: source.id,
      label: source.label,
      isRunning: source.isRunning
    }));

    this.#post({ type: 'sources', sources, current: this.#sources.current?.id ?? null });
  }

  #post(event: PreviewEvent): void {
    void this.#panel?.webview.postMessage(event);
  }
}

import { openTerminal } from 'greyhack-terminal-web';

import { ExtensionApi, ExtensionTarget } from '../webview/extension-target';
import { loadPageWasm } from '../webview/wasm';
import type { PreviewEvent, PreviewRequest, SourceDescription } from './messages';

const api = new ExtensionApi();
const canvas = document.getElementById('terminal') as HTMLCanvasElement;
const titleText = document.getElementById('window-title-text')!;
const sourcePicker = document.getElementById('source-picker')!;
const sourceSelect = document.getElementById('window-source') as HTMLSelectElement;

/** `Terminal (main.src)`, as the title names the source. */
function describe(source: SourceDescription | undefined, isListed: boolean): string {
  if (source === undefined) return 'Terminal';

  return `Terminal (${source.label})${isListed && !source.isRunning ? ' · ended' : ''}`;
}

/** Shows the selected source in the title, and a list of the sources while there are several. */
function showSources(sources: readonly SourceDescription[], currentId: number | null): void {
  const current = sources.find((source) => source.id === currentId);

  titleText.textContent = describe(current, false);
  sourcePicker.classList.toggle('has-choices', sources.length > 1);
  sourceSelect.replaceChildren(
    ...sources.map((source) => new Option(describe(source, true), String(source.id), false, source.id === currentId))
  );
}

sourceSelect.addEventListener('change', () => {
  const request: PreviewRequest = { type: 'selectSource', id: Number(sourceSelect.value) };

  api.postMessage(request);
});

let page: ReturnType<typeof openTerminal> | undefined;

try {
  page = openTerminal(canvas, new ExtensionTarget(api), loadPageWasm());
} catch (error) {
  const failure = document.createElement('p');

  failure.className = 'render-failure';
  failure.textContent = `Cannot render the terminal preview: ${error instanceof Error ? error.message : String(error)}`;
  canvas.replaceWith(failure);
}

window.addEventListener('message', ({ data }: MessageEvent<unknown>) => {
  if (typeof data !== 'object' || data === null || !('type' in data)) return;

  const event = data as PreviewEvent;

  if (event.type === 'sources') showSources(event.sources, event.current);
  else page?.setLineLimits(event.lineLimits ?? undefined);
});

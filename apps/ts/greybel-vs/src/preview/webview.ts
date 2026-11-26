import { openTerminal } from 'greyhack-terminal-web';

import { ExtensionApi, ExtensionTarget } from '../webview/extension-target';
import { loadPageWasm } from '../webview/wasm';
import type { PreviewEvent, PreviewRequest, SourceDescription } from './messages';

const api = new ExtensionApi();
const canvas = document.getElementById('terminal') as HTMLCanvasElement;
const titleText = document.getElementById('window-title-text')!;
const sourcePicker = document.getElementById('source-picker')!;
const sourceSelect = document.getElementById('window-source') as HTMLSelectElement;

function describeSource(source: SourceDescription | undefined, isListEntry: boolean): string {
  if (source === undefined) return 'Terminal';

  return `Terminal (${source.label})${isListEntry && !source.isActive ? ' · ended' : ''}`;
}

function showSources(sources: readonly SourceDescription[], currentId: number | null): void {
  const currentSource = sources.find((source) => source.id === currentId);

  titleText.textContent = describeSource(currentSource, false);
  sourcePicker.classList.toggle('has-choices', sources.length > 1);
  sourceSelect.replaceChildren(
    ...sources.map(
      (source) => new Option(describeSource(source, true), String(source.id), false, source.id === currentId)
    )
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
  const failureElement = document.createElement('p');

  failureElement.className = 'render-failure';
  failureElement.textContent = `Cannot render the terminal preview: ${error instanceof Error ? error.message : String(error)}`;
  canvas.replaceWith(failureElement);
}

window.addEventListener('message', ({ data }: MessageEvent<unknown>) => {
  if (typeof data !== 'object' || data === null || !('type' in data)) return;

  const event = data as PreviewEvent;

  if (event.type === 'sources') showSources(event.sources, event.currentSourceId);
  else page?.setLineLimits(event.lineLimits ?? undefined);
});

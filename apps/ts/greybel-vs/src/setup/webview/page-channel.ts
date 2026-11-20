import type { PageRequest, PanelEvent } from '../messages';

interface VsCodeApi {
  postMessage(message: unknown): void;
}

declare function acquireVsCodeApi(): VsCodeApi;

/** Relays messages between the setup page and the extension. */
export class PageChannel {
  readonly #api = acquireVsCodeApi();

  post(request: PageRequest): void {
    this.#api.postMessage(request);
  }

  /** Calls `listener` with each event of the extension; the returned function removes it. */
  listen(listener: (event: PanelEvent) => void): () => void {
    const receive = ({ data }: MessageEvent<PanelEvent>) => listener(data);

    window.addEventListener('message', receive);

    return () => window.removeEventListener('message', receive);
  }
}

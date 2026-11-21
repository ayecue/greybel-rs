import type { PageRequest, PanelEvent } from '../messages';

/** Carries the setup page's requests to the extension and the extension's events to the page. */
export interface SetupChannel {
  post(request: PageRequest): void;
  /** Calls `listener` with each event of the extension; the returned function removes it. */
  listen(listener: (event: PanelEvent) => void): () => void;
}

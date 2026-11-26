import type { PageRequest, PanelEvent } from '../messages';

export interface SetupChannel {
  post(request: PageRequest): void;
  listen(listener: (event: PanelEvent) => void): () => void;
}

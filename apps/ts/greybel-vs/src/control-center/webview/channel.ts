import type { PageRequest, PanelEvent } from '../../setup/messages';
import type { SetupChannel } from '../../setup/webview/setup-channel';
import type { ControlCenterEvent, ControlCenterRequest } from '../messages';

interface VsCodeApi {
  postMessage(message: unknown): void;
  getState(): unknown;
  setState(state: unknown): void;
}

export interface ViewState {
  readonly collapsedPanes: readonly string[];
}

declare function acquireVsCodeApi(): VsCodeApi;

export class ControlCenterChannel {
  readonly #api = acquireVsCodeApi();

  post(request: ControlCenterRequest): void {
    this.#api.postMessage(request);
  }

  get viewState(): ViewState {
    const state = this.#api.getState() as Partial<ViewState> | undefined;

    return { collapsedPanes: Array.isArray(state?.collapsedPanes) ? state.collapsedPanes : [] };
  }

  set viewState(state: ViewState) {
    this.#api.setState(state);
  }

  listen(listener: (event: ControlCenterEvent) => void): () => void {
    const receive = ({ data }: MessageEvent<ControlCenterEvent>) => listener(data);

    window.addEventListener('message', receive);

    return () => window.removeEventListener('message', receive);
  }

  createSetupChannel(): SetupChannel {
    return {
      post: (request: PageRequest) => this.post({ type: 'setup', request }),
      listen: (listener: (event: PanelEvent) => void) =>
        this.listen((event) => {
          if (event.type !== 'setup') return;

          listener(event.event);
        })
    };
  }
}

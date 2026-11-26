import type { JobRecord } from '../jobs/job';
import type { WorldDescription } from '../launcher';
import type { PageRequest, PanelEvent } from '../setup/messages';

export interface GameSession {
  readonly hookVersion: string;
  readonly targetHookVersion: string;
  readonly gameVersion: string;
  readonly hasPlayer: boolean;
  readonly isSinglePlayer: boolean;
}

export interface GameState {
  readonly installText: string | null;
  readonly installFailure: string | null;
  readonly session: GameSession | null;
  readonly sessionFailure: string | null;
  readonly port: number;
  readonly isCheckActive: boolean;
}

export type ActionCommand =
  | 'greybel.buildRootFile'
  | 'greybel.import'
  | 'greybel.debug.runRootFile'
  | 'greybel.debug.debugRootFile'
  | 'greybel.api'
  | 'greybel.preview'
  | 'greybel.share'
  | 'greybel.selectProfile'
  | 'greybel.resetWorld'
  | 'greybel.createManifest';

export interface ControlCenterState {
  readonly jobs: readonly JobRecord[];
  readonly game: GameState | null;
  readonly gameUnavailability: string | null;
  readonly world: WorldDescription | null;
  readonly actions: readonly ActionCommand[];
}

export type ControlCenterRequest =
  | { readonly type: 'ready' }
  | { readonly type: 'refresh' }
  | { readonly type: 'cancelJob'; readonly id: number }
  | { readonly type: 'clearHistory' }
  | { readonly type: 'run'; readonly command: ActionCommand }
  | { readonly type: 'setup'; readonly request: PageRequest };

export type ControlCenterEvent =
  | { readonly type: 'state'; readonly state: ControlCenterState }
  | { readonly type: 'setup'; readonly event: PanelEvent }
  | { readonly type: 'openSetup' };

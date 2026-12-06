import type { JobRecord, ProfileSourceLocation } from '../jobs/job';
import type { WorldListEntry } from 'greybel-runtime-client';

import type { WorldDescription } from '../daemon/world';
import type { PageRequest, PanelEvent } from '../setup/messages';

/** `size` is a string as `postMessage` can't send a `bigint`. */
export type WorldStorageEntry = Omit<WorldListEntry.Fields, 'size'> & {
  readonly size: string;
  readonly isRunning: boolean;
};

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
  | 'greybel.debug.runWithProfiling'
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
  readonly worldEntries: readonly WorldStorageEntry[] | null;
  readonly actions: readonly ActionCommand[];
}

export type ControlCenterRequest =
  | { readonly type: 'ready' }
  | { readonly type: 'refresh' }
  | { readonly type: 'cancelJob'; readonly id: number }
  | { readonly type: 'clearHistory' }
  | { readonly type: 'rerunJob'; readonly id: number }
  | { readonly type: 'openSource'; readonly location: ProfileSourceLocation }
  | { readonly type: 'openOutput'; readonly sourceId: number }
  | { readonly type: 'deleteWorld'; readonly seed: string; readonly isRunning: boolean }
  | { readonly type: 'run'; readonly command: ActionCommand }
  | { readonly type: 'setup'; readonly request: PageRequest };

export type ControlCenterEvent =
  | { readonly type: 'state'; readonly state: ControlCenterState }
  | { readonly type: 'showProfile'; readonly id: number }
  | { readonly type: 'setup'; readonly event: PanelEvent }
  | { readonly type: 'openSetup' };

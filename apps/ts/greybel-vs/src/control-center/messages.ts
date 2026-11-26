import type { JobRecord } from '../jobs/job';
import type { WorldDescription } from '../launcher';
import type { PageRequest, PanelEvent } from '../setup/messages';

/** The game the message hook reports: its versions, and whether a player is in a single-player or online session. */
export interface GameSession {
  readonly hookVersion: string;
  readonly targetHookVersion: string;
  readonly gameVersion: string;
  readonly hasPlayer: boolean;
  readonly isSinglePlayer: boolean;
}

/** Grey Hack's installation and the running game, or why either is unknown. */
export interface GameState {
  /** The installation's status report as `StatusReportText` writes it. */
  readonly installText: string | null;
  readonly installFailure: string | null;
  /** The running game; null when the message hook doesn't respond on `port`. */
  readonly session: GameSession | null;
  readonly sessionFailure: string | null;
  /** `greybel.createIngame.port`. */
  readonly port: number;
  readonly isCheckActive: boolean;
}

/** A button of the control center's Actions section and the command it runs. */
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
  /** Null when Grey Hack is unavailable; `gameUnavailability` explains why. */
  readonly game: GameState | null;
  readonly gameUnavailability: string | null;
  readonly world: WorldDescription | null;
  /** Commands the Actions section offers here. */
  readonly actions: readonly ActionCommand[];
}

/** A message of the control center page to the extension. */
export type ControlCenterRequest =
  | { readonly type: 'ready' }
  | { readonly type: 'refresh' }
  | { readonly type: 'cancelJob'; readonly id: number }
  | { readonly type: 'clearHistory' }
  | { readonly type: 'run'; readonly command: ActionCommand }
  | { readonly type: 'setup'; readonly request: PageRequest };

/** A message of the extension to the control center page. */
export type ControlCenterEvent =
  | { readonly type: 'state'; readonly state: ControlCenterState }
  | { readonly type: 'setup'; readonly event: PanelEvent }
  /** Shows the setup in the page, as `Greybel: Set up Grey Hack` does. */
  | { readonly type: 'openSetup' };

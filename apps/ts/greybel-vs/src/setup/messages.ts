import type { SetupForm } from './plan';

/** File kind selected by a setup-page button. */
export type FileTarget = 'bepinexZip' | 'hookAssembly';

/** A message of the setup page to the extension. */
export type PageRequest =
  | { readonly type: 'ready' }
  | { readonly type: 'locate' }
  | { readonly type: 'chooseFolder' }
  | { readonly type: 'chooseFile'; readonly target: FileTarget }
  | { readonly type: 'checkPort'; readonly port: number }
  | { readonly type: 'copy'; readonly text: string }
  | { readonly type: 'apply'; readonly form: SetupForm };

/** The game's status for the page; `resetsForm` replaces the page's choices with the ones that complete the setup. */
export interface SetupState {
  /** The status report as `StatusReportText` writes it. */
  readonly reportText: string | null;
  readonly locateFailure: string | null;
  /** `greybel.createIngame.port`. */
  readonly settingPort: number;
  /** Node's `process.platform` of the extension host. */
  readonly platform: string;
  readonly resetsForm: boolean;
}

/** A message of the extension to the setup page. */
export type PanelEvent =
  | { readonly type: 'state'; readonly state: SetupState }
  | { readonly type: 'file'; readonly target: FileTarget; readonly path: string }
  | { readonly type: 'portUsage'; readonly port: number; readonly isInUse: boolean }
  | { readonly type: 'progress'; readonly message: string }
  | { readonly type: 'completion'; readonly message: string }
  | { readonly type: 'failure'; readonly message: string };

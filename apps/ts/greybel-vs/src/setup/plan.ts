import type { StatusReport } from './tool';

export type BepInExMajor = 5 | 6;

export type BepInExChoice =
  | { readonly kind: 'retain' }
  | { readonly kind: 'install'; readonly major: BepInExMajor }
  | { readonly kind: 'zip'; readonly file: string | null }
  | { readonly kind: 'remove' };

export type HookChoice =
  | { readonly kind: 'retain' }
  | { readonly kind: 'release' }
  | { readonly kind: 'file'; readonly file: string | null }
  | { readonly kind: 'remove' };

/** The choices of the setup page; `port` is the text of its port field. */
export interface SetupForm {
  readonly bepinex: BepInExChoice;
  readonly hook: HookChoice;
  readonly port: string;
  readonly removeSteamApi: boolean;
}

/** A change greyhack-setup makes to the game. */
export type GameChange =
  | { readonly kind: 'installBepInEx'; readonly major: BepInExMajor }
  | { readonly kind: 'installBepInExZip'; readonly file: string }
  | { readonly kind: 'removeBepInEx' }
  | { readonly kind: 'installHookRelease'; readonly major: BepInExMajor | null }
  | { readonly kind: 'installHookFile'; readonly major: BepInExMajor | null; readonly file: string }
  | { readonly kind: 'removeHook' }
  | { readonly kind: 'setPort'; readonly port: number }
  | { readonly kind: 'removeSteamApi'; readonly file: string };

/** A game change, or setting `greybel.createIngame.port` to the hook's port. */
export type SetupChange = GameChange | { readonly kind: 'setPortSetting'; readonly port: number };

export type SetupPlanResult =
  | { readonly kind: 'changes'; readonly changes: readonly SetupChange[] }
  | { readonly kind: 'problem'; readonly problem: string };

/** Derives the changes of a setup form for one game status, in the order greyhack-setup's window runs them. */
export class SetupPlan {
  static readonly DEFAULT_PORT = 7777;
  static readonly REPOSITORY = 'ayecue/greybel-rs';

  readonly #report: StatusReport;
  readonly #settingPort: number;

  /** `settingPort` is `greybel.createIngame.port`, the port the extension connects to. */
  constructor(report: StatusReport, settingPort: number) {
    this.#report = report;
    this.#settingPort = settingPort;
  }

  /** The plugin file name, without `.dll`, of the message hook for BepInEx `major`. */
  static getAssemblyName(major: BepInExMajor): string {
    return major === 5 ? 'GreyHackMessageHook5' : 'GreyHackMessageHook';
  }

  /** greyhack-setup's arguments for `change`. */
  static toArguments(change: GameChange): string[] {
    const bepinex = (major: BepInExMajor | null) => (major === null ? [] : ['--bepinex', String(major)]);

    switch (change.kind) {
      case 'installBepInEx':
        return ['bepinex', 'install', ...bepinex(change.major)];
      case 'installBepInExZip':
        return ['bepinex', 'install', '--zip', change.file];
      case 'removeBepInEx':
        return ['bepinex', 'remove'];
      case 'installHookRelease':
        return ['hook', 'install', ...bepinex(change.major)];
      case 'installHookFile':
        return ['hook', 'install', '--assembly', change.file, ...bepinex(change.major)];
      case 'removeHook':
        return ['hook', 'remove'];
      case 'setPort':
        return ['configure', '--port', String(change.port)];
      case 'removeSteamApi':
        return ['remove-duplicate-steam-api'];
    }
  }

  /** The game's port, the hook's default without a configured one. */
  get gamePort(): number {
    return this.#report.status.port ?? SetupPlan.DEFAULT_PORT;
  }

  /** The choices that complete the setup, on the port the extension connects to. */
  createForm(): SetupForm {
    const { status } = this.#report;

    return {
      bepinex: status.bepinex === null ? { kind: 'install', major: 5 } : { kind: 'retain' },
      hook: status.readiness.kind === 'ready' ? { kind: 'retain' } : { kind: 'release' },
      port: String(this.#settingPort),
      removeSteamApi: status.duplicateSteamApi !== null
    };
  }

  createResult(form: SetupForm): SetupPlanResult {
    const changes: SetupChange[] = [];
    const problem = (text: string): SetupPlanResult => ({ kind: 'problem', problem: text });

    switch (form.bepinex.kind) {
      case 'retain':
        break;
      case 'install':
        changes.push({ kind: 'installBepInEx', major: form.bepinex.major });
        break;
      case 'zip':
        if (form.bepinex.file === null) return problem('Choose a BepInEx zip file.');
        changes.push({ kind: 'installBepInExZip', file: form.bepinex.file });
        break;
      case 'remove':
        changes.push({ kind: 'removeBepInEx' });
        break;
    }

    const major = this.#getHookMajor(form.bepinex);

    switch (form.hook.kind) {
      case 'retain':
        break;
      case 'remove':
        changes.push({ kind: 'removeHook' });
        break;
      default:
        if (!this.#hasBepInExAfter(form.bepinex)) {
          return problem("The message hook needs BepInEx, which won't be installed.");
        }

        if (form.hook.kind === 'release') {
          changes.push({ kind: 'installHookRelease', major });
          break;
        }

        if (form.hook.file === null) return problem("Choose the message hook's file.");

        if (major !== null && SetupPlan.#getFileStem(form.hook.file) !== SetupPlan.getAssemblyName(major)) {
          return problem(
            `${form.hook.file} is the wrong file. BepInEx ${major} needs ${SetupPlan.getAssemblyName(major)}.dll.`
          );
        }

        changes.push({ kind: 'installHookFile', major, file: form.hook.file });
    }

    const port = SetupPlan.parsePort(form.port);

    if (port === null) return problem('Enter a port: a whole number from 1 to 65535.');
    if (port !== this.gamePort) changes.push({ kind: 'setPort', port });

    const { duplicateSteamApi } = this.#report.status;

    if (form.removeSteamApi && duplicateSteamApi !== null) {
      changes.push({ kind: 'removeSteamApi', file: duplicateSteamApi });
    }

    if (port !== this.#settingPort) changes.push({ kind: 'setPortSetting', port });

    return { kind: 'changes', changes };
  }

  describe(change: SetupChange): string {
    switch (change.kind) {
      case 'installBepInEx': {
        const release = this.#report.bepinexReleases.find((candidate) => candidate.major === change.major);

        return release === undefined
          ? `Download BepInEx ${change.major} and install it`
          : `Download BepInEx ${release.version} from ${release.url} and install it`;
      }

      case 'installBepInExZip':
        return `Install BepInEx from ${change.file}`;
      case 'removeBepInEx':
        return 'Remove BepInEx (plugins and settings are retained)';
      case 'installHookRelease':
        return `Download the message hook of ${this.#report.hookRelease} from github.com/${SetupPlan.REPOSITORY} and install it`;
      case 'installHookFile':
        return `Install the message hook from ${change.file}`;
      case 'removeHook':
        return 'Remove the message hook';
      case 'setPort':
        return `Set the port to ${change.port}`;
      case 'removeSteamApi':
        return `Remove the duplicate libsteam_api.dylib (${change.file})`;
      case 'setPortSetting':
        return `Set greybel.createIngame.port to ${change.port}`;
    }
  }

  /** `text` as a port from 1 to 65535, or `null`. */
  static parsePort(text: string): number | null {
    const digits = text.trim();
    const port = Number(digits);

    return /^\d+$/.test(digits) && port >= 1 && port <= 65535 ? port : null;
  }

  static #getFileStem(path: string): string {
    return (path.split(/[\\/]/).pop() ?? '').replace(/\.[^.]*$/, '');
  }

  /** The BepInEx major the hook is for: the one being installed, otherwise the installed one. */
  #getHookMajor(choice: BepInExChoice): BepInExMajor | null {
    switch (choice.kind) {
      case 'install':
        return choice.major;
      case 'retain':
        return (this.#report.status.bepinex?.major as BepInExMajor | undefined) ?? null;
      default:
        return null;
    }
  }

  #hasBepInExAfter(choice: BepInExChoice): boolean {
    return choice.kind === 'retain' ? this.#report.status.bepinex !== null : choice.kind !== 'remove';
  }
}

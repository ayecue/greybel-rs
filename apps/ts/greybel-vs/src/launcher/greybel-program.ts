import { spawn } from 'child_process';
import { dirname, join } from 'path';
import { Uri, workspace } from 'vscode';
import { type DaemonCommand, DEFAULT_IDLE_TIMEOUT_SECONDS } from 'greybel-daemon-client';
import type { ToolchainRequest } from 'greybel-daemon-client/web';

import { Configuration } from '../settings';
import type { ExtensionToolchain } from './toolchain/extension-toolchain';
import { ToolchainVersion } from './toolchain/version';

/**
 * The greybel program of the toolchain the desktop extension runs everything with, `greybel world` and
 * `greybel setup`, beside the programs of the same toolchain ([`programPath`]): `greybel-daemon`, which starts
 * `greybel-runtime`, `greybel-builder` and `greyhack-world-server` for the window, and `greybel-lsp`. A development
 * build has them in dist/bin, and its tasks start the programs of that folder; a published extension uses the version
 * the daemon installed for [`ExtensionToolchain`], and its tasks request the daemon's programs of that version.
 */
export class GreybelProgram {
  static readonly SUFFIX = process.platform === 'win32' ? '.exe' : '';
  static readonly FILE = `greybel${GreybelProgram.SUFFIX}`;
  /** The toolchain's programs, without the platform's executable suffix. */
  static readonly PROGRAMS = [
    'greybel',
    'greybel-daemon',
    'greybel-runtime',
    'greybel-builder',
    'greyhack-world-server',
    'greybel-lsp'
  ] as const;

  constructor(
    readonly path: string,
    /** The toolchain version, or undefined for dist/bin of a development build. */
    readonly version: string | undefined,
    /** The store the daemon installed the version in, or undefined for dist/bin of a development build. */
    readonly toolchain?: ExtensionToolchain
  ) {}

  /** The versions a task requests from the daemon, or undefined for the programs of dist/bin. */
  get toolchainRequest(): ToolchainRequest | undefined {
    return this.toolchain === undefined ? undefined : ToolchainVersion.request;
  }

  /** The folder of the programs a task starts, or undefined when the task requests [`toolchainRequest`]. */
  get taskFolder(): string | undefined {
    return this.toolchain === undefined ? this.folder : undefined;
  }

  /** The command that starts the daemon of this toolchain. */
  get daemonCommand(): DaemonCommand {
    if (this.toolchain !== undefined) return this.toolchain.createDaemonCommand(this.programPath('greybel-daemon'));

    return {
      program: this.programPath('greybel-daemon'),
      args: [],
      idleTimeout: DEFAULT_IDLE_TIMEOUT_SECONDS,
      automaticUpdate: new Configuration().getSettings().daemon.autoUpdate ? ToolchainVersion.VERSION : undefined
    };
  }

  /** The folder of the toolchain's programs. */
  get folder(): string {
    return dirname(this.path);
  }

  /** The path of the toolchain's program `name`, such as `greybel-runtime`. */
  programPath(name: (typeof GreybelProgram.PROGRAMS)[number]): string {
    return join(this.folder, `${name}${GreybelProgram.SUFFIX}`);
  }

  /** dist/bin/greybel of the extension at `extensionUri`, which only development builds contain. */
  static ofExtension(extensionUri: Uri): GreybelProgram {
    return new GreybelProgram(Uri.joinPath(extensionUri, 'dist', 'bin', GreybelProgram.FILE).fsPath, undefined);
  }

  /** dist/bin/greybel of a development build of the extension at `extensionUri`. */
  static async ofDevelopmentBuild(extensionUri: Uri): Promise<GreybelProgram | undefined> {
    const program = GreybelProgram.ofExtension(extensionUri);
    const exists = await workspace.fs.stat(Uri.file(program.path)).then(
      () => true,
      () => false
    );

    return exists ? program : undefined;
  }

  /** dist/bin/greybel of a development build, else the installed version of `toolchain` this extension accepts. */
  static async find(extensionUri: Uri, toolchain: ExtensionToolchain): Promise<GreybelProgram | undefined> {
    return (await GreybelProgram.ofDevelopmentBuild(extensionUri)) ?? toolchain.find();
  }

  /** Why the program can't run on this system, such as on Android, which refuses files of an app's folders. */
  tryLaunch(): Promise<Error | undefined> {
    return new Promise((resolve) => {
      const child = spawn(this.path, ['--version'], { stdio: 'ignore' });

      child.once('spawn', () => {
        child.kill();
        resolve(undefined);
      });
      child.once('error', (error) => resolve(error));
    });
  }
}

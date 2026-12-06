import { spawn } from 'child_process';
import { dirname, join } from 'path';
import { Uri, workspace } from 'vscode';
import { type DaemonCommand, DEFAULT_IDLE_TIMEOUT_SECONDS } from 'greybel-daemon-client';
import type { ToolchainRequest } from 'greybel-daemon-client/web';

import { Configuration } from '../settings/configuration';
import type { ExtensionToolchain } from './toolchain/installation';
import { ToolchainVersion } from './toolchain/version';

/** Development builds run dist/bin; published ones request this extension's toolchain version from the daemon. */
export class GreybelProgram {
  static readonly SUFFIX = process.platform === 'win32' ? '.exe' : '';
  static readonly FILE = `greybel${GreybelProgram.SUFFIX}`;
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
    readonly version: string | undefined,
    readonly toolchain?: ExtensionToolchain
  ) {}

  get toolchainRequest(): ToolchainRequest | undefined {
    return this.toolchain === undefined ? undefined : ToolchainVersion.request;
  }

  get taskFolder(): string | undefined {
    return this.toolchain === undefined ? this.folder : undefined;
  }

  get daemonCommand(): DaemonCommand {
    if (this.toolchain !== undefined) return this.toolchain.createDaemonCommand(this.getProgramPath('greybel-daemon'));

    return {
      program: this.getProgramPath('greybel-daemon'),
      args: [],
      idleTimeout: DEFAULT_IDLE_TIMEOUT_SECONDS,
      automaticUpdate: new Configuration().getSettings().daemon.autoUpdate ? ToolchainVersion.VERSION : undefined
    };
  }

  get folder(): string {
    return dirname(this.path);
  }

  getProgramPath(name: (typeof GreybelProgram.PROGRAMS)[number]): string {
    return join(this.folder, `${name}${GreybelProgram.SUFFIX}`);
  }

  /** Only development builds contain dist/bin. */
  static createForExtension(extensionUri: Uri): GreybelProgram {
    return new GreybelProgram(Uri.joinPath(extensionUri, 'dist', 'bin', GreybelProgram.FILE).fsPath, undefined);
  }

  static async findDevelopmentBuild(extensionUri: Uri): Promise<GreybelProgram | undefined> {
    const program = GreybelProgram.createForExtension(extensionUri);
    const isPresent = await workspace.fs.stat(Uri.file(program.path)).then(
      () => true,
      () => false
    );

    return isPresent ? program : undefined;
  }

  static async find(extensionUri: Uri, toolchain: ExtensionToolchain): Promise<GreybelProgram | undefined> {
    return (await GreybelProgram.findDevelopmentBuild(extensionUri)) ?? toolchain.find();
  }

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

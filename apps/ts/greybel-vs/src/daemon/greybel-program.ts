import { spawn } from 'child_process';
import { dirname, join } from 'path';
import { type DaemonCommand, DEFAULT_IDLE_TIMEOUT_SECONDS, ProgramBlock } from 'greybel-daemon-client';
import type { ToolchainRequest } from 'greybel-daemon-client/web';

import { Configuration } from '../settings/configuration';
import { ToolchainVersion } from './toolchain/version';

export class GreybelProgram {
  static readonly SUFFIX = process.platform === 'win32' ? '.exe' : '';
  /** The only program the extension starts itself; the daemon starts the others. */
  static readonly FILE = `greybel-daemon${GreybelProgram.SUFFIX}`;
  static readonly PROGRAMS = [
    'greybel-daemon',
    'greybel-runtime',
    'greybel-builder',
    'greybel-doctor',
    'greyhack-world-server',
    'greybel-lsp'
  ] as const;

  static readonly PROBE_TIMEOUT_MS = 10_000;

  constructor(
    readonly path: string,
    readonly version: string | undefined,
    readonly toolchainStore?: string,
    readonly toolchainName = ToolchainVersion.VERSION
  ) {}

  get toolchainRequest(): ToolchainRequest | undefined {
    return this.toolchainStore === undefined ? undefined : ToolchainVersion.createRequest(this.toolchainName);
  }

  get daemonCommand(): DaemonCommand {
    const isUpdateAutomatic =
      new Configuration().getSettings().daemon.autoUpdate && !ToolchainVersion.isDevelopment(this.toolchainName);

    return {
      program: this.path,
      args: this.toolchainStore === undefined ? [] : ['--toolchains', this.toolchainStore],
      idleTimeout: DEFAULT_IDLE_TIMEOUT_SECONDS,
      automaticUpdate: isUpdateAutomatic ? this.toolchainName : undefined
    };
  }

  get folder(): string {
    return dirname(this.path);
  }

  getProgramPath(name: (typeof GreybelProgram.PROGRAMS)[number]): string {
    return join(this.folder, `${name}${GreybelProgram.SUFFIX}`);
  }

  /** Android app folders, noexec mounts and macOS quarantine can prevent daemon execution. */
  async probe(timeoutMs = GreybelProgram.PROBE_TIMEOUT_MS): Promise<void> {
    const startTime = Date.now();
    const result = await new Promise<ProbeResult>((resolve) => {
      try {
        const child = spawn(this.path, ['--version'], { stdio: 'ignore', windowsHide: true });
        const timer = setTimeout(() => {
          child.kill();
          resolve({ kind: 'timeout' });
        }, timeoutMs);

        child.once('error', (error) => {
          clearTimeout(timer);
          resolve({ kind: 'error', error });
        });
        child.once('exit', (code, signal) => {
          clearTimeout(timer);
          resolve({ kind: 'exit', code, signal });
        });
      } catch (error) {
        // Node throws the spawn errors it can't name, such as Windows refusing to start the program.
        resolve({ kind: 'error', error });
      }
    });

    switch (result.kind) {
      case 'error':
        throw new Error(await ProgramBlock.explainSpawnError(this.path, result.error));
      case 'exit':
        if (result.code === 0) return;

        throw new Error(
          (await ProgramBlock.explainEnd(this.path, result.signal, Date.now() - startTime)) ??
            `greybel-daemon --version ${result.signal === null ? `exited with code ${result.code}` : `ended by ${result.signal}`}`
        );
      case 'timeout':
        throw new Error(
          (await ProgramBlock.explainUnresponsiveness(this.path, timeoutMs)) ??
            `greybel-daemon --version didn't exit within ${Math.round(timeoutMs / 1000)} s`
        );
    }
  }
}

type ProbeResult =
  | { readonly kind: 'timeout' }
  | { readonly kind: 'error'; readonly error: unknown }
  | { readonly kind: 'exit'; readonly code: number | null; readonly signal: NodeJS.Signals | null };

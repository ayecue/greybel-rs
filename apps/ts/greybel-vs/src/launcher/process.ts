import { spawn } from 'child_process';
import { Transport } from 'duplex-core';
import { StreamDriver } from 'duplex-driver-stdio';
import { Uri } from 'vscode';

import type { Launcher, Peer } from '../launcher';

export class ProcessLauncher implements Launcher {
  readonly #extensionUri: Uri;
  readonly #binary: string;
  readonly #args: readonly string[];

  /** Creates a launcher for dist/bin/`binary` of the extension at `extensionUri`, with `args`. */
  constructor(extensionUri: Uri, binary: string, args: readonly string[] = []) {
    this.#extensionUri = extensionUri;
    this.#binary = binary;
    this.#args = args;
  }

  /** Returns the path to this extension's native binary. */
  getBinaryPath(): string {
    return Uri.joinPath(
      this.#extensionUri,
      'dist',
      'bin',
      process.platform === 'win32' ? `${this.#binary}.exe` : this.#binary
    ).fsPath;
  }

  tryLaunch(): Promise<Error | undefined> {
    return new Promise((resolve) => {
      const child = spawn(this.getBinaryPath(), this.#args, { stdio: 'ignore' });

      child.once('spawn', () => {
        child.kill();
        resolve(undefined);
      });
      child.once('error', (error) => resolve(error));
    });
  }

  launch(): Peer {
    const child = spawn(this.getBinaryPath(), this.#args, { stdio: ['pipe', 'pipe', 'inherit'] });

    return {
      transport: Transport.of(StreamDriver.child(child)),
      stop: () => child.kill()
    };
  }
}

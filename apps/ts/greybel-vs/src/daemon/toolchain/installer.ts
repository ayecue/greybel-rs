import { spawn } from 'child_process';
import { createHash, randomUUID } from 'crypto';
import { chmod, mkdir, rm, writeFile } from 'fs/promises';
import { join } from 'path';
import { createInterface } from 'readline';
import { ProgramBlock } from 'greybel-daemon-client';

import { GreybelProgram } from '../greybel-program';
import { ReleaseFeed } from './release-feed';

export class DaemonInstaller {
  /** greybel-toolchain's folder of the store's downloads, which isn't a version. */
  static readonly DOWNLOADS = '.downloads';

  readonly #folder: string;
  readonly #feed: ReleaseFeed;

  constructor(folder: string, feed: ReleaseFeed) {
    this.#folder = folder;
    this.#feed = feed;
  }

  async install(reportProgress: (message: string) => void): Promise<void> {
    reportProgress('Downloading greybel-daemon');

    const program = await this.#download();

    try {
      await this.#run(program, reportProgress);
    } finally {
      await rm(program, { force: true });
    }
  }

  /** A new file of its own, so concurrent installs never share one. */
  async #download(): Promise<string> {
    const asset = await this.#feed.getDaemonAsset();
    const response = await fetch(asset.url);

    if (!response.ok) throw new Error(`${asset.url} responded with ${response.status}`);

    const content = Buffer.from(await response.arrayBuffer());
    const sha256 = createHash('sha256').update(content).digest('hex');

    if (sha256 !== asset.sha256.toLowerCase()) {
      throw new Error(`${asset.url} has the SHA-256 ${sha256} instead of ${asset.sha256}`);
    }

    const folder = join(this.#folder, DaemonInstaller.DOWNLOADS);
    const program = join(folder, `greybel-daemon-${process.pid}-${randomUUID()}${GreybelProgram.SUFFIX}`);

    await mkdir(folder, { recursive: true });
    await writeFile(program, content);
    await chmod(program, 0o755);

    return program;
  }

  #run(program: string, reportProgress: (message: string) => void): Promise<void> {
    return new Promise((resolve, reject) => {
      const child = spawn(program, ['toolchain', 'install', '--toolchains', this.#folder], {
        stdio: ['ignore', 'pipe', 'pipe'],
        windowsHide: true
      });
      const errors: string[] = [];
      let hasSpawnError = false;

      createInterface({ input: child.stdout }).on('line', reportProgress);
      createInterface({ input: child.stderr }).on('line', (line) => errors.push(line));
      child.once('error', (error) => {
        hasSpawnError = true;
        void ProgramBlock.explainSpawnError(program, error).then((message) => reject(new Error(message)));
      });
      child.once('close', (code, signal) => {
        if (hasSpawnError) return;
        if (code === 0) resolve();
        else
          reject(
            new Error(
              errors.join('\n').trim() ||
                `greybel-daemon toolchain install ${signal === null ? `exited with code ${code}` : `ended by ${signal}`}`
            )
          );
      });
    });
  }
}

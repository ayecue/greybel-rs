import { createHash, randomUUID } from 'crypto';
import { chmod, mkdir, rename, rm, stat, writeFile } from 'fs/promises';
import { join } from 'path';

import {
  type DaemonAccess,
  type DaemonCommand,
  DaemonConnection,
  DaemonFailure,
  type DaemonSession,
  DEFAULT_IDLE_TIMEOUT_SECONDS
} from 'greybel-daemon-client';

import { Configuration } from '../../settings/configuration';
import { GreybelProgram } from '../greybel-program';
import { ReleaseFeed } from './release-feed';
import { ToolchainVersion } from './version';

/** Starts the standalone daemon from `.bootstrap` when none runs; the daemon installs every toolchain version. */
export class DaemonBootstrap {
  /** Not a version, so the daemon's store skips it. */
  static readonly FOLDER = '.bootstrap';

  readonly #folder: string;
  readonly #feed: ReleaseFeed;
  readonly #getAccess: () => DaemonAccess;

  constructor(folder: string, feed: ReleaseFeed, getAccess: () => DaemonAccess) {
    this.#folder = folder;
    this.#feed = feed;
    this.#getAccess = getAccess;
  }

  get program(): string {
    return join(
      this.#folder,
      DaemonBootstrap.FOLDER,
      ToolchainVersion.VERSION,
      `greybel-daemon${GreybelProgram.SUFFIX}`
    );
  }

  createDaemonCommand(program: string): DaemonCommand {
    return {
      program,
      args: ['--toolchains', this.#folder],
      idleTimeout: DEFAULT_IDLE_TIMEOUT_SECONDS,
      automaticUpdate: new Configuration().getSettings().daemon.autoUpdate ? ToolchainVersion.VERSION : undefined
    };
  }

  async connect(canDownload: boolean, reportProgress: (message: string) => void): Promise<DaemonSession | undefined> {
    const access = this.#getAccess();

    try {
      return await DaemonConnection.open(access);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isAbsent) throw error;
    }

    if (!(await DaemonBootstrap.#exists(this.program))) {
      if (!canDownload) return undefined;

      reportProgress('Downloading greybel-daemon');
      await this.#download();
    }

    return DaemonConnection.openOrStart(access, this.createDaemonCommand(this.program));
  }

  async #download(): Promise<void> {
    const asset = await this.#feed.getDaemonAsset();
    const response = await fetch(asset.url);

    if (!response.ok) throw new Error(`${asset.url} responded with ${response.status}`);

    const content = Buffer.from(await response.arrayBuffer());
    const sha256 = createHash('sha256').update(content).digest('hex');

    if (sha256 !== asset.sha256.toLowerCase()) {
      throw new Error(`${asset.url} has the SHA-256 ${sha256} instead of ${asset.sha256}`);
    }

    const program = this.program;
    const temporaryPath = `${program}.${process.pid}-${randomUUID()}`;

    await mkdir(join(program, '..'), { recursive: true });

    try {
      await writeFile(temporaryPath, content);
      await chmod(temporaryPath, 0o755);
      await rename(temporaryPath, program);
    } finally {
      await rm(temporaryPath, { force: true });
    }
  }

  static #exists(path: string): Promise<boolean> {
    return stat(path).then(
      () => true,
      () => false
    );
  }
}

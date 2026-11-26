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

import { Configuration } from '../../settings';
import { GreybelProgram } from '../greybel-program';
import { ReleaseFeed } from './release-feed';
import { ToolchainVersion } from './version';

/**
 * Connects to the machine's daemon; when none runs, starts the standalone `greybel-daemon` of
 * [`ToolchainVersion.VERSION`] in `.bootstrap` of the toolchain store, downloaded from the release feed when it isn't
 * there. Every version of the toolchain is the daemon's to install, record, match and prune.
 */
export class DaemonBootstrap {
  /** Folder of the toolchain store with the standalone daemons, which isn't a version, so the daemon's store skips it. */
  static readonly FOLDER = '.bootstrap';

  readonly #folder: string;
  readonly #feed: ReleaseFeed;
  readonly #access: () => DaemonAccess;

  /** The standalone daemons of the toolchain store `folder`, from `feed`, for the daemon `access` gives. */
  constructor(folder: string, feed: ReleaseFeed, access: () => DaemonAccess) {
    this.#folder = folder;
    this.#feed = feed;
    this.#access = access;
  }

  /** The standalone daemon of [`ToolchainVersion.VERSION`]. */
  get program(): string {
    return join(
      this.#folder,
      DaemonBootstrap.FOLDER,
      ToolchainVersion.VERSION,
      `greybel-daemon${GreybelProgram.SUFFIX}`
    );
  }

  /**
   * The command that starts the daemon `program` with the toolchain store, and updates an older daemon to
   * [`ToolchainVersion.VERSION`] with `greybel.daemon.autoUpdate`.
   */
  createDaemonCommand(program: string): DaemonCommand {
    return {
      program,
      args: ['--toolchains', this.#folder],
      idleTimeout: DEFAULT_IDLE_TIMEOUT_SECONDS,
      automaticUpdate: new Configuration().getSettings().daemon.autoUpdate ? ToolchainVersion.VERSION : undefined
    };
  }

  /**
   * A connection to the running daemon, else to the standalone daemon this starts; undefined when that one isn't
   * downloaded and `isDownloadAllowed` is false.
   */
  async connect(isDownloadAllowed: boolean, progress: (message: string) => void): Promise<DaemonSession | undefined> {
    const access = this.#access();

    try {
      return await DaemonConnection.open(access);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isAbsent) throw error;
    }

    if (!(await DaemonBootstrap.#exists(this.program))) {
      if (!isDownloadAllowed) return undefined;

      progress('Downloading greybel-daemon');
      await this.#download();
    }

    return DaemonConnection.openOrStart(access, this.createDaemonCommand(this.program));
  }

  /** Downloads the standalone daemon for this system and checks its SHA-256. */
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
    const temporary = `${program}.${process.pid}-${randomUUID()}`;

    await mkdir(join(program, '..'), { recursive: true });

    try {
      await writeFile(temporary, content);
      await chmod(temporary, 0o755);
      await rename(temporary, program);
    } finally {
      await rm(temporary, { force: true });
    }
  }

  static #exists(path: string): Promise<boolean> {
    return stat(path).then(
      () => true,
      () => false
    );
  }
}

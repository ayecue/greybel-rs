import { rm } from 'fs/promises';
import { join } from 'path';
import { FileType, Uri, workspace } from 'vscode';
import { ChannelError } from '@typeport/duplex-core';
import {
  DaemonAccess,
  DaemonConnection,
  DaemonFailure,
  type DaemonSession,
  DataManager,
  FindToolchain,
  ProgramPath,
  type ToolchainInfo,
  ToolchainLookupFailure
} from 'greybel-daemon-client';

import { Configuration } from '../../settings/configuration';
import { GreybelProgram } from '../greybel-program';
import { DaemonInstaller } from './installer';
import { ReleaseFeed } from './release-feed';
import { ToolchainVersion } from './version';

export class ExtensionToolchain {
  /** A store version is complete only with all of greybel-toolchain's `ReleaseArchive::PROGRAMS`. */
  static readonly PROGRAMS = ['greybel', ...GreybelProgram.PROGRAMS] as const;

  readonly folder: string;
  readonly version: string;
  readonly #feed: ReleaseFeed;
  readonly #getAccess: () => DaemonAccess;
  readonly #installer: DaemonInstaller;
  #installation: Promise<GreybelProgram> | undefined;

  constructor(
    folder = DataManager.createForCurrentUser().toolchainsFolder,
    feed = new ReleaseFeed(),
    getAccess: () => DaemonAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port),
    version = ToolchainVersion.VERSION
  ) {
    this.folder = folder;
    this.version = version;
    this.#feed = feed;
    this.#getAccess = getAccess;
    this.#installer = new DaemonInstaller(folder, feed);
  }

  createProgram(): GreybelProgram {
    return new GreybelProgram(
      join(this.folder, ...this.version.split('/'), GreybelProgram.FILE),
      this.version,
      this.folder,
      this.version
    );
  }

  /** Uses a running daemon or the versioned store without starting one. */
  async find(): Promise<GreybelProgram | undefined> {
    let daemon: DaemonSession;

    try {
      daemon = await DaemonConnection.open(this.#getAccess());
    } catch (error) {
      if (!(error instanceof DaemonFailure)) throw error;

      const program = await this.#findInStore();

      if (program === undefined && !error.isAbsent) throw error;

      return program;
    }

    try {
      return this.#createProgram(
        await daemon.channel.send(
          new FindToolchain({ toolchain: ToolchainVersion.createRequest(this.version), program: 'greybel-daemon' })
        )
      );
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ToolchainLookupFailure.Toolchain) return undefined;

      throw error;
    } finally {
      daemon.close();
    }
  }

  getDownloadSize(): Promise<number> {
    return this.#feed.getDownloadSize();
  }

  install(reportProgress: (message: string) => void): Promise<GreybelProgram> {
    this.#installation ??= this.#install(reportProgress).finally(() => {
      this.#installation = undefined;
    });

    return this.#installation;
  }

  async #install(reportProgress: (message: string) => void): Promise<GreybelProgram> {
    const access = this.#getAccess();
    let daemon: DaemonSession | undefined;

    // Earlier development builds started a daemon of their own from the store's `.bootstrap` folder.
    await rm(join(this.folder, '.bootstrap'), { recursive: true, force: true }).catch(() => undefined);

    try {
      daemon = await DaemonConnection.open(access);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isAbsent) throw error;
    }

    if (daemon !== undefined) return this.#installThrough(daemon, reportProgress);

    if ((await this.#findInStore()) === undefined) {
      if (ToolchainVersion.isDevelopment(this.version)) throw new Error(ToolchainVersion.describeBuild(this.version));

      await this.#installer.install(reportProgress);
    }

    const program = this.createProgram();

    reportProgress(`Starting greybel-daemon ${this.version}`);
    (await DaemonConnection.openOrStart(access, program.daemonCommand)).close();

    return program;
  }

  async #installThrough(daemon: DaemonSession, reportProgress: (message: string) => void): Promise<GreybelProgram> {
    try {
      reportProgress(`Installing greybel ${this.version}`);

      return this.#createProgram(
        await daemon.channel.send(
          new ProgramPath({ toolchain: ToolchainVersion.createRequest(this.version), program: 'greybel-daemon' })
        )
      );
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ToolchainLookupFailure.Toolchain) {
        throw new Error(error.failure.message);
      }

      throw error;
    } finally {
      daemon.close();
    }
  }

  async #findInStore(): Promise<GreybelProgram | undefined> {
    const program = this.createProgram();
    const filePresence = await Promise.all(
      ExtensionToolchain.PROGRAMS.map((name) => join(program.folder, `${name}${GreybelProgram.SUFFIX}`)).map((path) =>
        workspace.fs.stat(Uri.file(path)).then(
          (stat) => (stat.type & FileType.File) !== 0,
          () => false
        )
      )
    );

    return filePresence.every(Boolean) ? program : undefined;
  }

  #createProgram(toolchain: ToolchainInfo): GreybelProgram {
    return new GreybelProgram(toolchain.programPath, toolchain.version, this.folder, this.version);
  }
}

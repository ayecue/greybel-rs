import { ChannelError } from 'duplex-core';
import {
  DaemonAccess,
  type DaemonCommand,
  DataManager,
  FindToolchain,
  ProgramPath,
  type ToolchainInfo,
  ToolchainLookupFailure
} from 'greybel-daemon-client';

import { Configuration } from '../../settings/configuration';
import { GreybelProgram } from '../greybel-program';
import { DaemonBootstrap } from './bootstrap';
import { ReleaseFeed } from './release-feed';
import { ToolchainVersion } from './version';

export class ExtensionToolchain {
  readonly folder: string;
  readonly #feed: ReleaseFeed;
  readonly #bootstrap: DaemonBootstrap;
  #installation: Promise<GreybelProgram> | undefined;

  constructor(
    folder = DataManager.createForCurrentUser().toolchainsFolder,
    feed = new ReleaseFeed(),
    getAccess: () => DaemonAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port)
  ) {
    this.folder = folder;
    this.#feed = feed;
    this.#bootstrap = new DaemonBootstrap(folder, feed, getAccess);
  }

  createDaemonCommand(program: string): DaemonCommand {
    return this.#bootstrap.createDaemonCommand(program);
  }

  async find(): Promise<GreybelProgram | undefined> {
    const daemon = await this.#bootstrap.connect(false, () => {});

    if (daemon === undefined) return undefined;

    try {
      return this.#createProgram(
        await daemon.channel.send(new FindToolchain({ toolchain: ToolchainVersion.request, program: 'greybel' }))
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
    const daemon = await this.#bootstrap.connect(true, reportProgress);

    if (daemon === undefined) throw new Error('no greybel-daemon could be started');

    try {
      reportProgress(`Installing greybel ${ToolchainVersion.VERSION}`);

      return this.#createProgram(
        await daemon.channel.send(new ProgramPath({ toolchain: ToolchainVersion.request, program: 'greybel' }))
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

  #createProgram(toolchain: ToolchainInfo): GreybelProgram {
    return new GreybelProgram(toolchain.programPath, toolchain.version, this);
  }
}

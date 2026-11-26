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

import { Configuration } from '../../settings';
import { GreybelProgram } from '../greybel-program';
import { DaemonBootstrap } from './daemon-bootstrap';
import { ReleaseFeed } from './release-feed';
import { ToolchainVersion } from './version';

/**
 * The version of greybel this extension uses, which the machine's daemon installs in its toolchain store, `toolchains`
 * of the data folder, and starts its programs from. The daemon finds and installs it; [`DaemonBootstrap`] starts a
 * daemon when none runs.
 */
export class ExtensionToolchain {
  readonly folder: string;
  readonly #feed: ReleaseFeed;
  readonly #bootstrap: DaemonBootstrap;
  #installation: Promise<GreybelProgram> | undefined;

  /** The store in `folder` installing from `feed`, of the daemon `access` gives, `greybel.daemon.port` by default. */
  constructor(
    folder = DataManager.createForCurrentUser().toolchainsFolder,
    feed = new ReleaseFeed(),
    access: () => DaemonAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port)
  ) {
    this.folder = folder;
    this.#feed = feed;
    this.#bootstrap = new DaemonBootstrap(folder, feed, access);
  }

  /** The command that starts the daemon `program` with this store. */
  createDaemonCommand(program: string): DaemonCommand {
    return this.#bootstrap.createDaemonCommand(program);
  }

  /**
   * The greybel program of an installed version this extension accepts, which the daemon looks up; undefined when
   * none is installed, or when no daemon runs and the standalone daemon isn't downloaded.
   */
  async find(): Promise<GreybelProgram | undefined> {
    const daemon = await this.#bootstrap.connect(false, () => {});

    if (daemon === undefined) return undefined;

    try {
      return this.#program(
        await daemon.channel.send(new FindToolchain({ toolchain: ToolchainVersion.request, program: 'greybel' }))
      );
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ToolchainLookupFailure.Toolchain) return undefined;

      throw error;
    } finally {
      daemon.close();
    }
  }

  /** The size of the downloads an installation may need for this system, in bytes. */
  getDownloadSize(): Promise<number> {
    return this.#feed.getDownloadSize();
  }

  /**
   * Has the daemon install [`ToolchainVersion.VERSION`] and returns its greybel program; starts the standalone daemon
   * first when none runs, downloading it when needed. A second request while one runs gets the first one's result.
   */
  install(progress: (message: string) => void): Promise<GreybelProgram> {
    this.#installation ??= this.#install(progress).finally(() => {
      this.#installation = undefined;
    });

    return this.#installation;
  }

  async #install(progress: (message: string) => void): Promise<GreybelProgram> {
    const daemon = await this.#bootstrap.connect(true, progress);

    if (daemon === undefined) throw new Error('no greybel-daemon could be started');

    try {
      progress(`Installing greybel ${ToolchainVersion.VERSION}`);

      return this.#program(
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

  #program(toolchain: ToolchainInfo): GreybelProgram {
    return new GreybelProgram(toolchain.programPath, toolchain.version, this);
  }
}

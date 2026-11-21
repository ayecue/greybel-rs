import { ChannelError } from 'duplex-core';
import {
  DaemonAccess,
  type DaemonCommand,
  DataManager,
  FindToolchain,
  ProgramPath,
  StartFailure,
  type ToolchainInfo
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
  /** The installation in progress. */
  #installation: Promise<GreybelProgram> | undefined;

  /** The store in `folder` installing from `feed`, of the daemon `access` gives, `greybel.daemon.port` by default. */
  constructor(
    folder = DataManager.user().toolchainsFolder,
    feed = new ReleaseFeed(),
    access: () => DaemonAccess = () => DaemonAccess.onPort(new Configuration().get('daemon.port'))
  ) {
    this.folder = folder;
    this.#feed = feed;
    this.#bootstrap = new DaemonBootstrap(folder, feed, access);
  }

  /** The command that starts the daemon `program` with this store. */
  daemonCommand(program: string): DaemonCommand {
    return this.#bootstrap.daemonCommand(program);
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
      if (error instanceof ChannelError && error.failure instanceof StartFailure.Toolchain) return undefined;

      throw error;
    } finally {
      daemon.close();
    }
  }

  /** The size of the downloads an installation may need for this system, in bytes. */
  downloadSize(): Promise<number> {
    return this.#feed.downloadSize();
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
      if (error instanceof ChannelError && error.failure instanceof StartFailure.Toolchain) {
        throw new Error(error.failure.message);
      }

      throw error;
    } finally {
      daemon.close();
    }
  }

  #program(toolchain: ToolchainInfo): GreybelProgram {
    return new GreybelProgram(toolchain.program, toolchain.version, this);
  }
}

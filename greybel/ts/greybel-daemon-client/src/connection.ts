import { spawn } from 'node:child_process';
import { connect, type Socket } from 'node:net';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import process from 'node:process';
import { createInterface } from 'node:readline';

import { Transport } from 'duplex-core';
import { StreamDriver } from 'duplex-driver-stdio';

import { DaemonHost } from './host.js';
import { DEFAULT_PORT } from './protocol.generated.js';
import { DaemonFailure, DaemonSession } from './session.js';
import { TokenHandshake } from './token-handshake.js';

/** Time the daemon has to print its port after starting. */
const RESPONSE_TIMEOUT = 10_000;

/**
 * Where the daemon listens and the file with the token a client opens connections with, as the Rust
 * `greybel_daemon_server::DaemonAccess`.
 */
export class DaemonAccess {
  /** The daemon protocol's `DEFAULT_PORT`. */
  static readonly DEFAULT_PORT = DEFAULT_PORT;

  constructor(
    readonly port: number,
    readonly tokenFile: string
  ) {}

  /** The daemon on `port` with its token file `<port>.token` in the daemon folder of the user's data folder. */
  static createForPort(port: number): DaemonAccess {
    return new DaemonAccess(port, join(DataManager.createForCurrentUser().daemonFolder, `${port}.token`));
  }

  /** A connection to the daemon's loopback port; rejects with an absent [`DaemonFailure`] when nothing listens there. */
  connect(): Promise<Socket> {
    const socket = connect({ host: '127.0.0.1', port: this.port });

    return new Promise((resolve, reject) => {
      socket.once('connect', () => resolve(socket));
      socket.once('error', () => reject(new DaemonFailure(`no daemon runs on port ${this.port}`, true)));
    });
  }
}

/**
 * The layout of Greybel's folder in the user's data folder, as the Rust `greybel_data_manager::DataManager`: `daemon`
 * with the daemon's token files, `toolchains` with the installed versions of greybel and `worlds` with the saved worlds.
 */
export class DataManager {
  /** The environment variable naming another folder for the daemon's token files, for tests. */
  static readonly DAEMON_VARIABLE = 'GREYBEL_DAEMON_FOLDER';

  constructor(readonly root: string) {}

  /**
   * `greybel` in `~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_DATA_HOME` or
   * `~/.local/share` elsewhere; in the system's temporary folder on Windows without `APPDATA`, as greybel-data-manager
   * in Rust, so both find the daemon's token in the same folder.
   */
  static createForCurrentUser(): DataManager {
    switch (process.platform) {
      case 'darwin':
        return new DataManager(join(homedir(), 'Library', 'Application Support', 'greybel'));
      case 'win32':
        return new DataManager(join(process.env.APPDATA || tmpdir(), 'greybel'));
      default:
        return new DataManager(join(process.env.XDG_DATA_HOME || join(homedir(), '.local', 'share'), 'greybel'));
    }
  }

  /** The daemon's token files: `GREYBEL_DAEMON_FOLDER` when set, else `daemon`. */
  get daemonFolder(): string {
    return process.env[DataManager.DAEMON_VARIABLE] || join(this.root, 'daemon');
  }

  /** The installed versions of greybel. */
  get toolchainsFolder(): string {
    return join(this.root, 'toolchains');
  }

  /** The saved worlds, one database per seed. */
  get worldsFolder(): string {
    return join(this.root, 'worlds');
  }
}

/** The program and leading arguments that serve the daemon; `--port`, `--token-file` and `--idle-timeout` follow them. */
export interface DaemonCommand {
  readonly program: string;
  readonly args: readonly string[];
  /** Seconds without connections and tasks before a started daemon stops; 0 never stops it. */
  readonly idleTimeout: number;
  /**
   * The client's version of greybel: a daemon older than the client is updated to the newest release compatible with
   * it on connecting, once no runs or builds use it. Without, connecting to an older daemon fails.
   */
  readonly automaticUpdate?: string;
}

/** Opens connections to a machine's daemon over its loopback port. */
export class DaemonConnection {
  /** Connects to the daemon of `access` with the token of its token file. */
  static open(access: DaemonAccess): Promise<DaemonSession> {
    return new TokenHandshake(access.tokenFile).open(
      () => access.connect(),
      (socket, token) => DaemonConnection.#openWith(access, socket, token),
      (socket) => socket.destroy()
    );
  }

  static #openWith(access: DaemonAccess, socket: Socket, token: string): Promise<DaemonSession> {
    return DaemonSession.open(
      Transport.resolve(StreamDriver.fromTcp(socket)),
      token,
      `The Greybel daemon on port ${access.port}`,
      () => socket.destroy()
    );
  }

  /**
   * Connects to the daemon of `access`, starting it with `command` when no daemon serves its port, and updating it
   * when it is older than this client and `command` updates automatically.
   */
  static async openOrStart(access: DaemonAccess, command: DaemonCommand): Promise<DaemonSession> {
    try {
      return await DaemonConnection.open(access);
    } catch (error) {
      if (!(error instanceof DaemonFailure)) throw error;

      if (error.versionRefusal?.isProviderUpdate && command.automaticUpdate !== undefined) {
        await DaemonConnection.#update(access, command.automaticUpdate);

        return DaemonConnection.open(access);
      }

      if (!error.isAbsent) throw error;
    }

    await DaemonConnection.#start(access, command);

    return DaemonConnection.open(access);
  }

  /** Updates the daemon of `access` to the newest release compatible with `version`, unless tasks run. */
  static async #update(access: DaemonAccess, version: string): Promise<void> {
    const host = await DaemonHost.open(access);

    try {
      await host.update(version, `^${version}`, false);
    } catch (error) {
      throw new DaemonFailure(DaemonHost.describeUpdateFailure(error, access.port));
    } finally {
      host.close();
    }
  }

  /** Starts the daemon detached, so it outlives this process, and waits until it prints its port or ends. */
  static #start(access: DaemonAccess, command: DaemonCommand): Promise<void> {
    const child = spawn(
      command.program,
      [
        ...command.args,
        '--port',
        String(access.port),
        '--token-file',
        access.tokenFile,
        '--idle-timeout',
        String(command.idleTimeout)
      ],
      { detached: true, stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true }
    );

    child.unref();

    return new Promise((resolve) => {
      const lines = createInterface({ input: child.stdout });
      const timer = setTimeout(finish, RESPONSE_TIMEOUT);

      function finish(): void {
        clearTimeout(timer);
        lines.close();
        child.stdout.destroy();
        resolve();
      }

      lines.once('line', finish);
      child.once('error', finish);
      child.once('exit', finish);
    });
  }
}

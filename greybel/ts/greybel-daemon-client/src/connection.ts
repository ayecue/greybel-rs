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

const RESPONSE_TIMEOUT = 10_000;

export class DaemonAccess {
  static readonly DEFAULT_PORT = DEFAULT_PORT;

  constructor(
    readonly port: number,
    readonly tokenFile: string
  ) {}

  /** Token file `<port>.token` in the daemon folder of the user's data folder. */
  static createForPort(port: number): DaemonAccess {
    return new DaemonAccess(port, join(DataManager.createForCurrentUser().daemonFolder, `${port}.token`));
  }

  /** Rejects with an absent `DaemonFailure` when nothing listens. */
  connect(): Promise<Socket> {
    const socket = connect({ host: '127.0.0.1', port: this.port });

    return new Promise((resolve, reject) => {
      socket.once('connect', () => resolve(socket));
      socket.once('error', () => reject(new DaemonFailure(`no daemon runs on port ${this.port}`, true)));
    });
  }

  isAccepting(): Promise<boolean> {
    return this.connect().then(
      (socket) => {
        socket.destroy();

        return true;
      },
      () => false
    );
  }
}

export class DataManager {
  /** Overrides the token folder, for tests. */
  static readonly DAEMON_FOLDER_VARIABLE = 'GREYBEL_DAEMON_FOLDER';

  constructor(readonly root: string) {}

  /** Matches greybel-data-manager in Rust so both find the daemon's token in the same folder. */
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

  get daemonFolder(): string {
    return process.env[DataManager.DAEMON_FOLDER_VARIABLE] || join(this.root, 'daemon');
  }

  get toolchainsFolder(): string {
    return join(this.root, 'toolchains');
  }

  /** One database per seed. */
  get worldsFolder(): string {
    return join(this.root, 'worlds');
  }
}

/** `--port`, `--token-file` and `--idle-timeout` are appended to args. */
export interface DaemonCommand {
  readonly program: string;
  readonly args: readonly string[];
  /** 0 never stops it. */
  readonly idleTimeout: number;
  /** Without it, connecting to an older daemon fails. */
  readonly automaticUpdate?: string;
}

export class DaemonConnection {
  static open(access: DaemonAccess): Promise<DaemonSession> {
    return new TokenHandshake(access.port, access.tokenFile).open(
      () => access.connect(),
      (socket, token) => DaemonConnection.#openWith(access, socket, token),
      (socket) => socket.destroy()
    );
  }

  static async #openWith(access: DaemonAccess, socket: Socket, token: string): Promise<DaemonSession> {
    try {
      return await DaemonSession.open(
        Transport.resolve(StreamDriver.createFromTcp(socket)),
        token,
        `The Greybel daemon on port ${access.port}`,
        () => socket.destroy()
      );
    } catch (error) {
      // A program that isn't a Greybel daemon doesn't acknowledge the client or speaks another protocol.
      if (error instanceof DaemonFailure && !error.isAbsent && !error.isDenial && error.versionRefusal === undefined) {
        throw DaemonFailure.createPortConflict(access.port);
      }

      throw error;
    }
  }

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

    const hasPort = await DaemonConnection.#start(access, command);

    try {
      return await DaemonConnection.open(access);
    } catch (error) {
      // The new daemon couldn't take the port, and the program on it closes connections without an acknowledgement.
      if (!hasPort && error instanceof DaemonFailure && error.isAbsent && (await access.isAccepting())) {
        throw DaemonFailure.createPortConflict(access.port);
      }

      throw error;
    }
  }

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

  /** Detached so it outlives this process; waits until it prints its port, which it reports, or ends. */
  static #start(access: DaemonAccess, command: DaemonCommand): Promise<boolean> {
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
      const timer = setTimeout(() => finish(false), RESPONSE_TIMEOUT);

      function finish(hasPort: boolean): void {
        clearTimeout(timer);
        lines.close();
        child.stdout.destroy();
        resolve(hasPort);
      }

      lines.once('line', () => finish(true));
      child.once('error', () => finish(false));
      child.once('exit', () => finish(false));
    });
  }
}

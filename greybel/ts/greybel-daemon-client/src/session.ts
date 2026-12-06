import { ChannelError, type ConnectionFailure, ErrorCode, type Transport, type VersionRefusal } from 'duplex-core';

import { ClientChannel, DaemonCredentials, type DaemonInfo } from './client.generated.js';

const RESPONSE_TIMEOUT = 10_000;

export class DaemonFailure extends Error {
  constructor(
    message: string,
    /** Starting the daemon may resolve it. */
    readonly isAbsent = false,
    /** A daemon that started meanwhile may have replaced the token. */
    readonly isDenial = false,
    readonly versionRefusal?: VersionRefusal
  ) {
    super(message);
  }

  /** What accepts connections on the daemon's port isn't a Greybel daemon. */
  static createPortConflict(port: number): DaemonFailure {
    return new DaemonFailure(
      `port ${port} is used by another program or another user's Greybel daemon; choose another port with --daemon-port or ` +
        'GREYBEL_DAEMON_PORT, or with greybel.daemon.port in VS Code'
    );
  }
}

/** Channels of a controlled task are opened on `transport`. */
export class DaemonSession {
  readonly #close: () => void;

  private constructor(
    readonly transport: Transport,
    readonly channel: ClientChannel,
    readonly info: DaemonInfo,
    close: () => void
  ) {
    this.#close = close;
  }

  /** `name` describes the daemon in failures; `close` releases the `transport`. */
  static async open(transport: Transport, token: string, name: string, close: () => void): Promise<DaemonSession> {
    const channel = new ClientChannel(transport, new DaemonCredentials({ token }));

    try {
      return new DaemonSession(transport, channel, await DaemonSession.#awaitAcknowledgement(channel, name), close);
    } catch (error) {
      close();

      throw error;
    }
  }

  /** Ends the tasks it controls unless they are detached. */
  close(): void {
    this.channel.close();
    this.#close();
  }

  static #awaitAcknowledgement(channel: ClientChannel, name: string): Promise<DaemonInfo> {
    return new Promise((resolve, reject) => {
      const settle = (result: DaemonInfo | DaemonFailure): void => {
        clearTimeout(timer);
        hooks.forEach((dispose) => dispose());

        if (result instanceof DaemonFailure) reject(result);
        else resolve(result);
      };

      const timer = setTimeout(() => settle(new DaemonFailure(`${name} doesn't respond`)), RESPONSE_TIMEOUT);
      const hooks = [
        channel.subscribeAck((active) => settle(active.ack as DaemonInfo)),
        channel.subscribeFailure((failure) => settle(DaemonSession.#createFailure(failure, name))),
        channel.subscribeClose((end) => settle(DaemonSession.#createFailure({ reason: end.reason }, name)))
      ];
    });
  }

  static #createFailure(
    { reason, versionRefusal }: Pick<ConnectionFailure, 'reason'> & Partial<Pick<ConnectionFailure, 'versionRefusal'>>,
    name: string
  ): DaemonFailure {
    switch (reason) {
      case ErrorCode.Denial:
        return new DaemonFailure(`${name} refused the token; it may be another user's daemon`, false, true);
      case ErrorCode.ClosedChannel:
      case ErrorCode.ConnectionLoss:
        return new DaemonFailure(`${name} closed the connection during shutdown`, true);
      case ErrorCode.VersionMismatch:
      case ErrorCode.UnsupportedVersion:
        return new DaemonFailure(
          `${name}: ${versionRefusal?.toString() ?? ChannelError.describe(reason)}`,
          false,
          false,
          versionRefusal
        );
      default:
        return new DaemonFailure(`${name} uses another protocol than the Greybel daemon`);
    }
  }
}

import { ChannelError, type ConnectionFailure, ErrorCode, type Transport, type VersionRefusal } from 'duplex-core';

import { ClientChannel, DaemonCredentials, type DaemonInfo } from './client.generated.js';

/** Time the daemon has to accept a connection. */
const RESPONSE_TIMEOUT = 10_000;

/** Why the daemon can't be used. */
export class DaemonFailure extends Error {
  constructor(
    message: string,
    /**
     * No daemon serves the port: nothing listens on it, or the daemon there closed the connection because it stops;
     * starting the daemon may resolve the failure.
     */
    readonly isAbsent = false,
    /** The daemon refused the token, which a daemon that started meanwhile may have replaced. */
    readonly isDenial = false,
    /** The provider's and the client's versions when the daemon refused this client's daemon protocol. */
    readonly versionRefusal?: VersionRefusal
  ) {
    super(message);
  }
}

/** A connection to a daemon. Channels of a task the connection controls are opened on [`transport`]. */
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

  /**
   * Opens the daemon channel on `transport` with `token` and waits for the daemon to accept it; `name` describes the
   * daemon in failures, such as `the daemon on port 41741`, and `close` releases the transport.
   */
  static async open(transport: Transport, token: string, name: string, close: () => void): Promise<DaemonSession> {
    const channel = new ClientChannel(transport, new DaemonCredentials({ token }));

    try {
      return new DaemonSession(transport, channel, await DaemonSession.#acknowledgement(channel, name), close);
    } catch (error) {
      close();

      throw error;
    }
  }

  /** Closes the connection, which ends the tasks it controls unless they are detached. */
  close(): void {
    this.channel.close();
    this.#close();
  }

  static #acknowledgement(channel: ClientChannel, name: string): Promise<DaemonInfo> {
    return new Promise((resolve, reject) => {
      const settle = (result: DaemonInfo | DaemonFailure): void => {
        clearTimeout(timer);
        hooks.forEach((dispose) => dispose());

        if (result instanceof DaemonFailure) reject(result);
        else resolve(result);
      };

      const timer = setTimeout(() => settle(new DaemonFailure(`${name} doesn't respond`)), RESPONSE_TIMEOUT);
      const hooks = [
        channel.onAck((active) => settle(active.ack as DaemonInfo)),
        channel.onFailure((failure) => settle(DaemonSession.#failure(failure, name))),
        channel.onClose((end) => settle(DaemonSession.#failure({ reason: end.reason }, name)))
      ];
    });
  }

  static #failure(
    { reason, versionRefusal }: Pick<ConnectionFailure, 'reason'> & Partial<Pick<ConnectionFailure, 'versionRefusal'>>,
    name: string
  ): DaemonFailure {
    switch (reason) {
      case ErrorCode.Denial:
        return new DaemonFailure(`${name} refused the token; it may be another user's daemon`, false, true);
      case ErrorCode.ClosedChannel:
      case ErrorCode.ConnectionLoss:
        return new DaemonFailure(`${name} closed the connection while it stopped`, true);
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

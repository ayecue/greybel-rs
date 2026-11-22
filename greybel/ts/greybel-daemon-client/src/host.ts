import type { Socket } from 'node:net';

import { ChannelError, ErrorCode, Transport } from 'duplex-core';
import { StreamDriver } from 'duplex-driver-stdio';

import type { DaemonAccess } from './connection.js';
import {
  AdminChannel,
  type DaemonDescription,
  HostCredentials,
  Shutdown,
  Update,
  UpdateFailure,
  type UpdateResult
} from './host-admin.generated.js';
import { DaemonFailure } from './session.js';
import { TokenHandshake } from './token-handshake.js';

/** Time the daemon has to accept a connection. */
const RESPONSE_TIMEOUT = 10_000;

/** A daemon-host connection to a machine's daemon, which every version of the daemon accepts. */
export class DaemonHost {
  private constructor(
    readonly channel: AdminChannel,
    /** The daemon's version, process and running tasks, as of the connection. */
    readonly description: DaemonDescription,
    readonly socket: Socket
  ) {}

  /** Connects to the daemon of `access` with the token of its token file. */
  static open(access: DaemonAccess): Promise<DaemonHost> {
    return new TokenHandshake(access.tokenFile).open(
      () => access.connect(),
      (socket, token) => DaemonHost.#openWith(access, socket, token),
      (socket) => socket.destroy()
    );
  }

  static async #openWith(access: DaemonAccess, socket: Socket, token: string): Promise<DaemonHost> {
    try {
      const channel = new AdminChannel(Transport.resolve(StreamDriver.fromTcp(socket)), new HostCredentials({ token }));

      return new DaemonHost(channel, await DaemonHost.#acknowledgement(channel, access.port), socket);
    } catch (error) {
      socket.destroy();

      throw error;
    }
  }

  /**
   * Replaces the daemon with the daemon of the newest release that meets `requirement`, else of `version`, else of
   * the newest release; with `force`, the daemon stops running tasks first. Rejects with the daemon's `UpdateFailure`
   * as `ChannelError.failure`.
   */
  update(version: string | undefined, requirement: string | undefined, force: boolean): Promise<UpdateResult> {
    return this.channel.send(new Update({ version, requirement, force }));
  }

  /** Ends every task and stops the daemon. */
  shutdown(): void {
    this.channel.send(new Shutdown());
  }

  close(): void {
    this.channel.close();
    this.socket.destroy();
  }

  /** The text of an update's failure `error` for the daemon on `port`. */
  static describeUpdateFailure(error: unknown, port: number): string {
    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof UpdateFailure.Busy) {
      const tasks = failure.tasks.map((task) => `${task.id} (${task.title})`).join(', ');

      return `The Greybel daemon on port ${port} needs an update but runs tasks: ${tasks}.`;
    }

    if (
      failure instanceof UpdateFailure.Toolchain ||
      failure instanceof UpdateFailure.Replacement ||
      failure instanceof UpdateFailure.Unavailable
    ) {
      return `The Greybel daemon on port ${port} couldn't be updated: ${failure.message}`;
    }

    return `The connection to the Greybel daemon on port ${port} closed during its update: ${String(error)}`;
  }

  static #acknowledgement(channel: AdminChannel, port: number): Promise<DaemonDescription> {
    return new Promise((resolve, reject) => {
      const settle = (result: DaemonDescription | DaemonFailure): void => {
        clearTimeout(timer);
        hooks.forEach((dispose) => dispose());

        if (result instanceof DaemonFailure) reject(result);
        else resolve(result);
      };

      const timer = setTimeout(
        () => settle(new DaemonFailure(`the daemon on port ${port} doesn't respond`)),
        RESPONSE_TIMEOUT
      );
      const hooks = [
        channel.onAck((active) => settle(active.ack as DaemonDescription)),
        channel.onFailure((failure) =>
          settle(
            new DaemonFailure(
              failure.reason === ErrorCode.Denial
                ? `the daemon on port ${port} refused the token; it may be another user's daemon`
                : `the daemon on port ${port} doesn't administer itself: ${ChannelError.describe(failure.reason)}`,
              false,
              failure.reason === ErrorCode.Denial
            )
          )
        ),
        channel.onClose((end) =>
          settle(new DaemonFailure(`the daemon on port ${port} closed: ${ChannelError.describe(end.reason)}`))
        )
      ];
    });
  }
}

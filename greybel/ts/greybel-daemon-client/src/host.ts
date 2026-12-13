import type { Socket } from 'node:net';

import { ChannelError, ErrorCode, Transport } from '@typeport/duplex-core';
import { StreamDriver } from '@typeport/duplex-driver-stream';

import type { DaemonAccess } from './connection.js';
import {
  AdminChannel,
  type DaemonDescription,
  HostCredentials,
  Shutdown,
  Update,
  UpdateFailure,
  type UpdateResult
} from './daemon-host.client.generated.js';
import { DaemonFailure } from './session.js';
import { TokenHandshake } from './token-handshake.js';

const RESPONSE_TIMEOUT = 10_000;

/** Every daemon version accepts this connection. */
export class DaemonHost {
  private constructor(
    readonly channel: AdminChannel,
    /** As of the connection. */
    readonly description: DaemonDescription,
    readonly socket: Socket
  ) {}

  static open(access: DaemonAccess): Promise<DaemonHost> {
    return new TokenHandshake(access.port, access.tokenFile).open(
      () => access.connect(),
      (socket, token) => DaemonHost.#openWith(access, socket, token),
      (socket) => socket.destroy()
    );
  }

  static async #openWith(access: DaemonAccess, socket: Socket, token: string): Promise<DaemonHost> {
    try {
      const channel = new AdminChannel(
        Transport.resolve(StreamDriver.createFromTcp(socket)),
        new HostCredentials({ token })
      );

      return new DaemonHost(channel, await DaemonHost.#awaitAcknowledgement(channel, access.port), socket);
    } catch (error) {
      socket.destroy();

      throw error;
    }
  }

  /** With `force`, stops running tasks first; rejects with `UpdateFailure` as `ChannelError.failure`. */
  update(version: string | undefined, requirement: string | undefined, force: boolean): Promise<UpdateResult> {
    return this.channel.send(new Update({ version, requirement, force }));
  }

  shutdown(): void {
    this.channel.send(new Shutdown());
  }

  close(): void {
    this.channel.close();
    this.socket.destroy();
  }

  static describeUpdateFailure(error: unknown, port: number): string {
    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof UpdateFailure.Busy) {
      const tasks = failure.tasks.map((task) => `${task.id} (${task.title})`).join(', ');

      return `The Greybel daemon on port ${port} requires an update but has running tasks: ${tasks}.`;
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

  static #awaitAcknowledgement(channel: AdminChannel, port: number): Promise<DaemonDescription> {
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
        channel.subscribeAck((active) => settle(active.ack as DaemonDescription)),
        channel.subscribeFailure((failure) =>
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
        channel.subscribeClose((end) =>
          settle(new DaemonFailure(`the daemon on port ${port} closed: ${ChannelError.describe(end.reason)}`))
        )
      ];
    });
  }
}

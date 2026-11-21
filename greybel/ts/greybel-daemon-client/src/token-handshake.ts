import { readFile } from 'node:fs/promises';

import { DaemonFailure } from './session.js';

/**
 * The token a client opens a daemon connection with. A daemon binds its port before it writes its token file, and
 * writes the file before it accepts connections, so a client denied with a token that has changed since it read it
 * opened the connection to the daemon that replaced the previous one, and opens it again with the new token.
 */
export class TokenHandshake {
  readonly #tokenFile: string;

  constructor(tokenFile: string) {
    this.#tokenFile = tokenFile;
  }

  /**
   * Connects with `connect`, then opens the connection with `open` and the token of the token file; after a denial,
   * connects and opens once more when the token changed meanwhile. The token file is read after connecting, so a port
   * without a daemon is reported as such, not as a missing token file; `close` closes a connection the token file
   * can't be read for.
   */
  async open<S, T>(
    connect: () => Promise<S>,
    open: (socket: S, token: string) => Promise<T>,
    close: (socket: S) => void
  ): Promise<T> {
    const socket = await connect();
    let token: string;

    try {
      token = await this.#read();
    } catch (error) {
      close(socket);

      throw error;
    }

    try {
      return await open(socket, token);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isDenial) throw error;

      const current = await this.#read();

      if (current === token) throw error;

      return open(await connect(), current);
    }
  }

  async #read(): Promise<string> {
    try {
      return (await readFile(this.#tokenFile, 'utf8')).trim();
    } catch (error) {
      throw new DaemonFailure(`the daemon's token file ${this.#tokenFile} can't be read: ${String(error)}`);
    }
  }
}

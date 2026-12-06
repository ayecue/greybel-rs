import { readFile } from 'node:fs/promises';

import { DaemonFailure } from './session.js';

/** A denial with a changed token means a new daemon replaced the old; retry with the new token. */
export class TokenHandshake {
  readonly #port: number;
  readonly #tokenFile: string;

  constructor(port: number, tokenFile: string) {
    this.#port = port;
    this.#tokenFile = tokenFile;
  }

  /**
   * Reads the token file after connecting, so a port without a daemon is not reported as a missing token file. A port
   * that accepts the connection without a token file belongs to another program.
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
      if ((error as NodeJS.ErrnoException).code === 'ENOENT') throw DaemonFailure.createPortConflict(this.#port);

      throw new DaemonFailure(`the daemon's token file ${this.#tokenFile} can't be read: ${String(error)}`);
    }
  }
}

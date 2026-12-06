import { connect, createServer } from 'node:net';

/**
 * A loopback port no socket uses, for a test's daemon or server, found by listening on port 0 and closing the server.
 *
 * Linux creates sockets close-on-exec (`SOCK_CLOEXEC`), but macOS has no such flag and marks them only after creating
 * them. A process that any test starts in between inherits the probe's listener, which then outlives the probe and
 * accepts the connections meant for the test's daemon. A port that still accepts connections after the probe closed
 * its server went to such a process, so the search skips it.
 */
export class UnusedPort {
  static readonly #ATTEMPTS = 16;
  static readonly #CONNECT_TIME = 1000;

  static async find(): Promise<number> {
    for (let attempt = 0; attempt < UnusedPort.#ATTEMPTS; attempt++) {
      const port = await UnusedPort.#probe();

      if (!(await UnusedPort.#isAccepting(port))) return port;
    }

    throw new Error('no unused port that no inherited listener accepts connections on');
  }

  static #probe(): Promise<number> {
    return new Promise((resolve, reject) => {
      const server = createServer();

      server.once('error', reject);
      server.listen(0, '127.0.0.1', () => {
        const address = server.address();

        server.close(() => resolve(typeof address === 'object' && address !== null ? address.port : 0));
      });
    });
  }

  static #isAccepting(port: number): Promise<boolean> {
    return new Promise((resolve) => {
      const socket = connect({ host: '127.0.0.1', port });
      const finish = (isAccepting: boolean) => {
        socket.destroy();
        resolve(isAccepting);
      };

      socket.setTimeout(UnusedPort.#CONNECT_TIME, () => finish(false));
      socket.once('connect', () => finish(true));
      socket.once('error', () => finish(false));
    });
  }
}

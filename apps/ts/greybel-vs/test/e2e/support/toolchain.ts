import { createServer } from 'net';

/** A free loopback port, for a daemon of its own. */
export function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer();

    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();

      server.close(() => resolve(typeof address === 'object' && address !== null ? address.port : 0));
    });
  });
}

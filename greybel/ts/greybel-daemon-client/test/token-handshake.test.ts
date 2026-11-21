import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { DaemonFailure } from '../src/session.js';
import { TokenHandshake } from '../src/token-handshake.js';

const denial = () => new DaemonFailure('the daemon refused the token', false, true);

function tokenFile(token: string): string {
  const file = join(mkdtempSync(join(tmpdir(), 'greybel-token-')), 'daemon.token');

  writeFileSync(file, token);

  return file;
}

describe('the token handshake', () => {
  it('should open again with the token of a daemon that replaced the previous one', async () => {
    const file = tokenFile('old\n');
    const tokens: string[] = [];
    const opened = await new TokenHandshake(file).open(
      () => Promise.resolve(undefined),
      (_, token) => {
        tokens.push(token);

        if (token !== 'old') return Promise.resolve(token);

        writeFileSync(file, 'new');

        return Promise.reject(denial());
      },
      () => {}
    );

    expect([opened, tokens]).toEqual(['new', ['old', 'new']]);
  });

  it('should report a denial once when the token is unchanged', async () => {
    let attempts = 0;
    const failure = await new TokenHandshake(tokenFile('same'))
      .open(
        () => Promise.resolve(undefined),
        () => {
          attempts++;

          return Promise.reject(denial());
        },
        () => {}
      )
      .catch((error: unknown) => error);

    expect([(failure as DaemonFailure).isDenial, attempts]).toEqual([true, 1]);
  });

  it('should close the connection when the token file cannot be read', async () => {
    let isClosed = false;
    const failure = await new TokenHandshake('/nonexistent/greybel/daemon.token')
      .open(
        () => Promise.resolve(undefined),
        () => Promise.resolve(undefined),
        () => {
          isClosed = true;
        }
      )
      .catch((error: unknown) => error);

    expect([(failure as DaemonFailure).message, isClosed]).toEqual([expect.stringContaining('token file'), true]);
  });
});

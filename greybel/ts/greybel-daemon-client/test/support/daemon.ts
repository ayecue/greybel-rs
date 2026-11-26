import { execFileSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { inject } from 'vitest';

import { DaemonAccess, type DaemonCommand, DaemonHost, Stdio, type TaskDescription } from '../../src/index.js';

export const BUILD_TIMEOUT = 600_000;

export const EXAMPLES = ['example-daemon', 'endpoint-service'];

export const SERVICE: TaskDescription.Fields = {
  program: 'endpoint-service',
  arguments: [],
  kind: 'test',
  title: 'Address service',
  stdio: Stdio.Text,
  detached: true
};

export function getExamplesFolder(): string {
  const target = process.env.CARGO_TARGET_DIR ?? inject('target');

  return join(target, 'debug', 'examples');
}

export function buildExamples(): void {
  execFileSync(
    'cargo',
    ['build', '--quiet', '--package', 'greybel-daemon-server', ...EXAMPLES.flatMap((name) => ['--example', name])],
    { cwd: inject('rust'), stdio: 'inherit' }
  );
}

export function createDaemonCommand(): DaemonCommand {
  return {
    program: join(getExamplesFolder(), 'example-daemon'),
    args: ['--toolchains', join(tmpdir(), `greybel-daemon-client-toolchains-${process.pid}`)],
    idleTimeout: 30
  };
}

export async function createFreePortAccess(): Promise<DaemonAccess> {
  const port = await new Promise<number>((resolve) => {
    const server = createServer();

    server.listen(0, '127.0.0.1', () => {
      const address = server.address();

      server.close(() => resolve(typeof address === 'object' && address !== null ? address.port : 0));
    });
  });

  return new DaemonAccess(port, join(mkdtempSync(join(tmpdir(), 'greybel-daemon-ts-')), `${port}.token`));
}

export async function shutdown(access: DaemonAccess): Promise<void> {
  const host = await DaemonHost.open(access);

  host.shutdown();
  await host.channel.closeEvent;
  host.close();
}

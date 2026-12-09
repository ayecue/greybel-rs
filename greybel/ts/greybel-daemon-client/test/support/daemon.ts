import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { inject } from 'vitest';

import { DaemonAccess, type DaemonCommand, DaemonHost, Stdio, type TaskDescription } from '../../src/index.js';
import { UnusedPort } from './port.js';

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

const TOOLCHAIN_VERSION = '0.0.1';
const EXECUTABLE_SUFFIX = process.platform === 'win32' ? '.exe' : '';
/** A store version is complete only with all of greybel-toolchain's `ReleaseArchive::PROGRAMS`. */
const RELEASE_PROGRAMS = [
  'greybel',
  'greybel-daemon',
  'greybel-runtime',
  'greybel-builder',
  'greybel-doctor',
  'greyhack-world-server',
  'greybel-lsp'
];

let store: string | undefined;

function createToolchainStore(): string {
  if (store !== undefined) return store;

  const folder = mkdtempSync(join(tmpdir(), 'greybel-daemon-client-toolchains-'));
  const version = join(folder, TOOLCHAIN_VERSION);

  mkdirSync(version);

  for (const program of RELEASE_PROGRAMS) copyExample('example-daemon', join(version, program));
  for (const example of EXAMPLES) copyExample(example, join(version, example));

  store = folder;

  return folder;
}

function copyExample(example: string, program: string): void {
  copyFileSync(join(getExamplesFolder(), example + EXECUTABLE_SUFFIX), program + EXECUTABLE_SUFFIX);
}

export function createDaemonCommand(): DaemonCommand {
  const folder = createToolchainStore();

  return {
    program: join(folder, TOOLCHAIN_VERSION, 'example-daemon' + EXECUTABLE_SUFFIX),
    args: ['--toolchains', folder],
    idleTimeout: 30
  };
}

export async function createUnusedPortAccess(): Promise<DaemonAccess> {
  const port = await UnusedPort.find();

  return new DaemonAccess(port, join(mkdtempSync(join(tmpdir(), 'greybel-daemon-ts-')), `${port}.token`));
}

export async function shutdown(access: DaemonAccess): Promise<void> {
  const host = await DaemonHost.open(access);

  host.shutdown();
  await host.channel.closeEvent;
  host.close();
}

export function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

import { beforeAll, describe, expect, it } from 'vitest';

import { DaemonAccess, DaemonConnection, DaemonFailure, DaemonHost, List, Service } from '../src/index.js';
import {
  BUILD_TIMEOUT,
  SERVICE,
  buildExamples,
  createDaemonCommand,
  createFreePortAccess,
  shutdown
} from './support/daemon.js';

beforeAll(buildExamples, BUILD_TIMEOUT);

describe('the connection to the daemon', () => {
  it('should start the daemon when none runs and share a service', async () => {
    const access = await createFreePortAccess();
    const first = await DaemonConnection.openOrStart(access, createDaemonCommand());
    const second = await DaemonConnection.open(access);

    try {
      const [one, other] = await Promise.all([
        first.channel.send(new Service({ key: 'world:test', ...SERVICE })),
        second.channel.send(new Service({ key: 'world:test', ...SERVICE }))
      ]);
      const tasks = await second.channel.send(new List());

      expect(one.task).toBe(other.task);
      expect(one.endpoint).toMatch(/^127\.0\.0\.1:\d+$/);
      expect(tasks.map((task) => task.service)).toEqual(['world:test']);
    } finally {
      await shutdown(access);
      first.close();
      second.close();
    }
  });

  it('should report a daemon that refuses the token', async () => {
    const access = await createFreePortAccess();
    const connection = await DaemonConnection.openOrStart(access, createDaemonCommand());
    const failure = await DaemonConnection.open(new DaemonAccess(access.port, `${access.tokenFile}.other`)).catch(
      (error: unknown) => error
    );

    await shutdown(access);
    connection.close();

    expect(failure).toBeInstanceOf(DaemonFailure);
    expect((failure as DaemonFailure).message).toContain('token file');
  });

  it('should describe the daemon over the daemon host and update it to its own version without a replacement', async () => {
    const access = await createFreePortAccess();
    const connection = await DaemonConnection.openOrStart(access, createDaemonCommand());
    const host = await DaemonHost.open(access);

    try {
      const result = await host.update('0.0.1', undefined, false);

      expect([host.description.version, host.description.pid, result.isReplacement]).toEqual([
        connection.info.version,
        connection.info.pid,
        false
      ]);
    } finally {
      host.close();
      connection.close();
      await shutdown(access);
    }
  });

  it('should report that no daemon runs', async () => {
    const failure = await DaemonConnection.open(await createFreePortAccess()).catch((error: unknown) => error);

    expect(failure).toBeInstanceOf(DaemonFailure);
    expect((failure as DaemonFailure).isAbsent).toBe(true);
  });
});

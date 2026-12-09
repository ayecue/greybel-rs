import * as assert from 'assert';
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { join } from 'path';
import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, Describe, List } from 'greybel-daemon-client';

import { BuilderTaskRunner } from '../../src/builder/task-runner';
import { GreybelProgram } from '../../src/daemon/greybel-program';
import { NativeDaemon } from '../../src/daemon/native';
import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { DoctorClient } from '../../src/doctor/client';
import { DaemonUpdate } from '../../src/doctor/daemon-update';
import { DoctorTool } from '../../src/doctor/tool';
import { DoctorMonitor } from '../../src/overview/host/monitors/doctor-monitor';
import { GameMonitor } from '../../src/overview/host/monitors/game-monitor';
import { HookVersionWarning } from '../../src/setup/hook-version-warning';
import { SetupTool } from '../../src/setup/tool';
import { ENTRY, OUTPUT, waitForFiles } from './support/build';
import { DebugRecorder, PROGRAM } from './support/debug';
import { UnusedPort } from './support/port';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { FakeGame, SessionRecorder } from './support/setup';
import { TIMEOUT, fixture } from './support/workspace';

describe("the machine's daemon", function () {
  this.timeout(TIMEOUT);

  after(async () => {
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
  });

  it('should run builds as its tasks', async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
    await waitForFiles(fixture(OUTPUT), 3);

    const port = vscode.workspace.getConfiguration('greybel').get<number>('daemon.port')!;
    const connection = await DaemonConnection.open(DaemonAccess.createForPort(port));

    try {
      const tasks = await connection.channel.send(new List());
      const builds = tasks.filter((task) => task.kind === 'build');

      assert.ok(builds.length > 0, JSON.stringify(tasks.map((task) => task.title)));

      const build = await connection.channel.send(new Describe({ task: builds[0]!.id }));

      assert.deepStrictEqual([build.program, build.arguments], ['greybel-builder', []]);
    } finally {
      connection.close();
    }
  });

  it("should run the setup page's doctor as its task", async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll']);
    const recorder = new SessionRecorder();
    const port = vscode.workspace.getConfiguration('greybel').get<number>('daemon.port')!;

    try {
      await recorder.session.receive({ type: 'ready' });

      assert.strictEqual(recorder.report?.status.folder, game.folder);

      const connection = await DaemonConnection.open(DaemonAccess.createForPort(port));

      try {
        const tasks = await connection.channel.send(new List());
        const doctor = tasks.find((task) => task.kind === 'doctor');

        assert.strictEqual(doctor?.program, 'greybel-doctor', JSON.stringify(tasks.map((task) => task.title)));
      } finally {
        connection.close();
      }
    } finally {
      game.remove();
    }
  });

  it('should title runtime tasks with the job title', async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const config = vscode.workspace.getConfiguration('greybel');
    const recorder = new DebugRecorder();

    await config.update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);

    try {
      await recorder.start(fixture(PROGRAM), false);
      await recorder.awaitEnd();

      const port = config.get<number>('daemon.port')!;
      const connection = await DaemonConnection.open(DaemonAccess.createForPort(port));

      try {
        const tasks = await connection.channel.send(new List());

        assert.ok(
          tasks.some((task) => task.title === `Running ${PROGRAM}`),
          JSON.stringify(tasks.map((task) => task.title))
        );
      } finally {
        connection.close();
      }
    } finally {
      recorder.dispose();
      await config.update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });
});

describe("a daemon that doesn't respond", function () {
  this.timeout(TIMEOUT * 2);

  const folder = mkdtempSync(join(tmpdir(), 'greybel-vs-unresponsive-daemon-'));
  const program = join(folder, GreybelProgram.FILE);
  const pidFile = join(folder, 'pids');
  const readPids = () => (existsSync(pidFile) ? readFileSync(pidFile, 'utf8').trim().split('\n') : []);
  const isRunning = (pid: string) => {
    try {
      process.kill(Number(pid), 0);

      return true;
    } catch {
      return false;
    }
  };

  after(() => {
    readPids()
      .filter(isRunning)
      .forEach((pid) => process.kill(Number(pid), 'SIGKILL'));
    rmSync(folder, { recursive: true, force: true });
  });

  it('should be started once by an explicit check, killed on timeout and not started by refreshes', async function () {
    if (process.platform === 'win32' || RUNS_WEB_ASSEMBLY) this.skip();

    const daemonProgram = join(
      process.env.GREYBEL_TOOLCHAINS!,
      ...ToolchainVersion.VERSION.split('/'),
      GreybelProgram.FILE
    );

    // `GREYBEL_TEST_DAEMON_BLOCK` makes the spawned daemon block before it listens.
    writeFileSync(program, `#!/bin/sh\necho $$ >> "${pidFile}"\nexec "${daemonProgram}" "$@"\n`);
    chmodSync(program, 0o755);

    const access = new DaemonAccess(await UnusedPort.find(), join(folder, 'daemon.token'));
    const daemon = new NativeDaemon(new GreybelProgram(program, undefined), undefined, () => access);
    const doctor = new DoctorClient(daemon.dispatcher);
    const game = new GameMonitor(
      new SetupTool(doctor),
      new BuilderTaskRunner(daemon.dispatcher, new HookVersionWarning())
    );
    const health = new DoctorMonitor(new DoctorTool(doctor, new DaemonUpdate(() => access), folder));
    const refresh = () =>
      Promise.all([
        game.refresh(false),
        game.refreshSession(),
        health.refresh(false),
        daemon.worldStorage.list(false).catch(() => undefined)
      ]);

    try {
      await refresh();

      assert.deepStrictEqual(
        [readPids(), game.state.isDaemonAbsent, health.state.isDaemonAbsent, health.state.failure],
        [[], true, true, null]
      );

      process.env.GREYBEL_TEST_DAEMON_BLOCK = 'start';

      try {
        await Promise.all([health.refresh(true), game.refresh(true)]);
      } finally {
        delete process.env.GREYBEL_TEST_DAEMON_BLOCK;
      }

      const pids = readPids();
      const daemonPid = /^pid (\d+)$/m.exec(readFileSync(join(folder, 'daemon.run.lock'), 'utf8'))?.[1];

      assert.strictEqual(pids.length, 1, pids.join(', '));
      assert.strictEqual(isRunning(daemonPid!), false, `the daemon ${daemonPid} runs`);
      assert.ok(
        health.state.failure?.startsWith(
          `the daemon couldn't start: ${daemonProgram} didn't respond within 30 s and was stopped; see `
        ),
        health.state.failure ?? undefined
      );

      await refresh();
      await refresh();

      assert.deepStrictEqual(readPids(), pids);
    } finally {
      game.dispose();
      health.dispose();
    }
  });
});

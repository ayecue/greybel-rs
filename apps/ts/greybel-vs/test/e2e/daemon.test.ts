import * as assert from 'assert';
import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, Describe, List } from 'greybel-daemon-client';

import { ENTRY, OUTPUT, waitForFiles } from './support/build';
import { DebugRecorder, PROGRAM } from './support/debug';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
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

  it('should title runtime tasks with the job title', async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const config = vscode.workspace.getConfiguration('greybel');
    const recorder = new DebugRecorder();

    await config.update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);

    try {
      await recorder.start(fixture(PROGRAM), false);
      await recorder.terminated();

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

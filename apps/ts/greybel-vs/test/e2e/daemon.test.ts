import * as assert from 'assert';
import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, Describe, List } from 'greybel-daemon-client';

import { ENTRY, OUTPUT, waitForFiles } from './support/build';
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
});

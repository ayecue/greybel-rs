import * as assert from 'assert';
import { randomUUID } from 'crypto';
import { chmodSync, existsSync } from 'fs';
import { tmpdir } from 'os';
import { join } from 'path';
import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, DaemonHost } from 'greybel-daemon-client';

import { GreybelProgram } from '../../src/daemon/greybel-program';
import { ExtensionToolchain } from '../../src/daemon/toolchain/installation';
import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { ENTRY, OUTPUT, waitForFiles } from './support/build';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture } from './support/workspace';

describe('activation', function () {
  this.timeout(TIMEOUT);

  after(async () => {
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
  });

  it('should start no daemon until the first build', async () => {
    const extension = extensionUnderTest();
    const access = DaemonAccess.createForPort(vscode.workspace.getConfiguration('greybel').get<number>('daemon.port')!);

    assert.strictEqual(extension.isActive, false, 'this test runs first, before another test activates the extension');

    // The fixed test daemon folder can contain an earlier run's daemon.
    const host = await DaemonHost.open(access).catch(() => undefined);

    host?.shutdown();
    await host?.channel.closeEvent;
    host?.close();

    await extension.activate();
    await openFixture(ENTRY);

    assert.strictEqual(await access.canConnect(), false, 'a daemon runs after activation');

    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
    await waitForFiles(fixture(OUTPUT), 3);

    assert.strictEqual(await access.canConnect(), !RUNS_WEB_ASSEMBLY);

    if (RUNS_WEB_ASSEMBLY) return;

    const connection = await DaemonConnection.open(access);
    const program = new ExtensionToolchain().createProgram();

    connection.close();
    assert.strictEqual(connection.info.programPath, program.path);
    assert.ok(!existsSync(join(program.toolchainStore!, '.bootstrap')));
  });

  it("should run every development program from the store's folder of its branch", async () => {
    const toolchain = new ExtensionToolchain();
    const program = toolchain.createProgram();
    const files = (await vscode.workspace.fs.readDirectory(vscode.Uri.file(program.folder))).map(([name]) => name);

    assert.ok(ToolchainVersion.isDevelopment(), ToolchainVersion.VERSION);
    assert.strictEqual(program.folder, join(toolchain.folder, 'dev', ToolchainVersion.VERSION.slice('dev/'.length)));
    assert.deepStrictEqual(program.toolchainRequest?.requirement, undefined);

    for (const name of ['greybel', ...GreybelProgram.PROGRAMS]) {
      assert.ok(files.includes(`${name}${GreybelProgram.SUFFIX}`), files.join(', '));
    }

    // The WebAssembly run's store contains non-executable placeholders.
    const probe = program.probe();

    if (RUNS_WEB_ASSEMBLY) await assert.rejects(probe);
    else await probe;
  });
});

describe('the native program probe', function () {
  this.timeout(TIMEOUT);

  const folder = join(tmpdir(), `greybel-vs-probe-${randomUUID()}`);

  before(async () => {
    await vscode.workspace.fs.createDirectory(vscode.Uri.file(folder));
  });

  after(async () => {
    await vscode.workspace.fs.delete(vscode.Uri.file(folder), { recursive: true }).then(undefined, () => undefined);
  });

  async function createScript(name: string, content: string): Promise<GreybelProgram> {
    const path = join(folder, name);

    await vscode.workspace.fs.writeFile(vscode.Uri.file(path), Buffer.from(`#!/bin/sh\n${content}\n`));
    chmodSync(path, 0o755);

    return new GreybelProgram(path, undefined);
  }

  it('should reject a missing greybel-daemon', async () => {
    await assert.rejects(new GreybelProgram(join(folder, GreybelProgram.FILE), undefined).probe(), /ENOENT/);
  });

  it('should reject a greybel-daemon that exits with an error', async function () {
    if (process.platform === 'win32') this.skip();

    await assert.rejects((await createScript('failing', 'exit 3')).probe(), {
      message: 'greybel-daemon --version exited with code 3'
    });
  });

  it("should reject a greybel-daemon that doesn't exit within the time limit", async function () {
    if (process.platform === 'win32') this.skip();

    await assert.rejects((await createScript('unresponsive', 'exec sleep 30')).probe(1000), {
      message: "greybel-daemon --version didn't exit within 1 s"
    });
  });
});

import * as assert from 'assert';
import { execFileSync } from 'child_process';
import { createHash } from 'crypto';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'fs';
import { createServer, type Server } from 'http';
import { tmpdir } from 'os';
import { join } from 'path';
import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, DaemonHost, Start, Stdio } from 'greybel-daemon-client';
import { JsonWriter } from 'typecast-json';

import { GreybelProgram } from '../../src/daemon/greybel-program';
import { ExtensionToolchain } from '../../src/daemon/toolchain/installation';
import { ReleaseFeed } from '../../src/daemon/toolchain/release-feed';
import { ReleaseAsset, ReleaseManifest } from '../../src/daemon/toolchain/release.generated';
import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { UnusedPort } from './support/port';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT } from './support/workspace';

describe('the toolchain', function () {
  this.timeout(TIMEOUT);

  const folder = mkdtempSync(join(tmpdir(), 'greybel-vs-toolchain-'));
  const binaries = vscode.Uri.joinPath(extensionUnderTest().extensionUri, 'dist', 'bin').fsPath;
  let feed: Server;
  let feedUrl: string;
  let access: DaemonAccess;

  before(async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const release = join(folder, 'release');
    const archiveName = `greybel-${ToolchainVersion.VERSION}-${ReleaseFeed.getTarget()}`;
    const files: Record<string, Buffer> = {};

    mkdirSync(join(release, archiveName), { recursive: true });

    for (const program of GreybelProgram.PROGRAMS) {
      copyFileSync(
        join(binaries, `${program}${GreybelProgram.SUFFIX}`),
        join(release, archiveName, `${program}${GreybelProgram.SUFFIX}`)
      );
    }

    execFileSync('tar', ['-czf', join(release, `${archiveName}.tar.gz`), '-C', release, archiveName]);
    files[`/${ToolchainVersion.VERSION}/${archiveName}.tar.gz`] = readFileSync(join(release, `${archiveName}.tar.gz`));
    files[`/${ToolchainVersion.VERSION}/greybel-daemon`] = readFileSync(
      join(binaries, `greybel-daemon${GreybelProgram.SUFFIX}`)
    );
    feed = await new Promise<Server>((resolve) => {
      const server = createServer((request, response) => {
        const content = files[request.url ?? ''];

        response.writeHead(content === undefined ? 404 : 200).end(content);
      }).listen(0, '127.0.0.1', () => resolve(server));
    });

    const address = feed.address();

    feedUrl = `http://127.0.0.1:${typeof address === 'object' && address !== null ? address.port : 0}`;

    const asset = (path: string) =>
      new ReleaseAsset({
        url: `${feedUrl}${path}`,
        sha256: createHash('sha256').update(files[path]!).digest('hex'),
        size: files[path]!.length
      });
    const manifest = new ReleaseManifest({
      version: ToolchainVersion.VERSION,
      tag: `greybel/v${ToolchainVersion.VERSION}`,
      assets: { [ReleaseFeed.getTarget()]: asset(`/${ToolchainVersion.VERSION}/${archiveName}.tar.gz`) },
      daemons: { [ReleaseFeed.getTarget()]: asset(`/${ToolchainVersion.VERSION}/greybel-daemon`) }
    });
    const writer = new JsonWriter();

    manifest.writeJson(writer);
    files[`/${ToolchainVersion.VERSION}/release.json`] = Buffer.from(writer.getText());
    process.env.GREYBEL_UPDATE_URL = feedUrl;
    access = new DaemonAccess(await UnusedPort.find(), join(folder, 'daemon.token'));
  });

  after(async () => {
    delete process.env.GREYBEL_UPDATE_URL;

    if (access !== undefined) {
      const host = await DaemonHost.open(access).catch(() => undefined);

      host?.shutdown();
      await host?.channel.closeEvent;
      host?.close();
    }

    feed?.close();
    rmSync(folder, { recursive: true, force: true });
  });

  it('should download the standalone daemon, which installs the version that tasks then request', async () => {
    const store = join(folder, 'toolchains');
    const toolchain = new ExtensionToolchain(store, new ReleaseFeed(feedUrl), () => access);

    assert.strictEqual(await toolchain.find(), undefined);

    const program = await toolchain.install(() => undefined);
    const availableProgram = await toolchain.find();
    const connection = await DaemonConnection.open(access);

    try {
      const task = await connection.channel.send(
        new Start({
          program: 'greybel-builder',
          toolchain: program.toolchainRequest,
          programFolder: program.taskFolder,
          arguments: [],
          kind: 'build',
          title: 'Toolchain test',
          stdio: Stdio.Protocol,
          detached: false,
          services: [],
          relays: []
        })
      );

      assert.deepStrictEqual(
        [
          program.path,
          program.version,
          availableProgram?.path,
          task.toolchainVersion,
          connection.info.toolchainFolder,
          program.daemonCommand.program
        ],
        [
          join(store, ToolchainVersion.VERSION, GreybelProgram.FILE),
          ToolchainVersion.VERSION,
          join(store, ToolchainVersion.VERSION, GreybelProgram.FILE),
          ToolchainVersion.VERSION,
          store,
          join(store, ToolchainVersion.VERSION, `greybel-daemon${GreybelProgram.SUFFIX}`)
        ]
      );
    } finally {
      connection.close();
    }
  });
});

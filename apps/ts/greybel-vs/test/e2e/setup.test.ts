import * as assert from 'assert';
import { existsSync } from 'fs';
import * as vscode from 'vscode';

import { ProcessLauncher } from '../../src/launcher/process';
import type { PageRequest } from '../../src/setup/messages';
import { SetupPanel } from '../../src/setup/panel';
import { SetupTool } from '../../src/setup/tool';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { ErrorMessageStub, FakeGame, SessionRecorder } from './support/setup';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, waitFor } from './support/workspace';

describe('setting up Grey Hack', function () {
  this.timeout(TIMEOUT);

  it('should load the setup page with Preact from jsDelivr', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const { extensionUri } = extensionUnderTest();
    const setup = new SetupPanel(
      extensionUri,
      new SetupTool(new ProcessLauncher(extensionUri, 'greyhack-setup').getBinaryPath())
    );
    const requests: PageRequest[] = [];

    setup.panel.webview.onDidReceiveMessage((request: PageRequest) => requests.push(request));

    try {
      await waitFor('the page to load', () => requests.some((request) => request.type === 'ready'));
    } finally {
      setup.dispose();
    }
  });

  it('should send the status of the game in GREY_HACK_PATH and remove its message hook', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll', 'BepInEx/plugins/GreyHackMessageHook5.dll']);
    const recorder = new SessionRecorder();

    try {
      await recorder.session.receive({ type: 'ready' });

      assert.strictEqual(recorder.state.report?.status.hook, 'GreyHackMessageHook5');
      assert.strictEqual(
        recorder.state.report?.readinessText,
        'Setup is done. The message hook connects on port 7777.'
      );

      await recorder.session.receive({
        type: 'apply',
        form: { bepinex: { kind: 'retain' }, hook: { kind: 'remove' }, port: '7777', removeSteamApi: false }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), []);
      assert.ok(
        recorder.getEvents('completion')[0]?.message.startsWith("Not ready: the message hook isn't installed."),
        JSON.stringify(recorder.events)
      );
      assert.strictEqual(recorder.state.report?.status.hook, null);
      assert.ok(!existsSync(game.path('BepInEx/plugins/GreyHackMessageHook5.dll')));
    } finally {
      game.remove();
    }
  });

  it("should set the game's port and greybel.createIngame.port", async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll', 'BepInEx/plugins/GreyHackMessageHook5.dll']);
    const recorder = new SessionRecorder();
    const config = () => vscode.workspace.getConfiguration('greybel');

    try {
      await recorder.session.receive({ type: 'ready' });
      await recorder.session.receive({
        type: 'apply',
        form: { bepinex: { kind: 'retain' }, hook: { kind: 'retain' }, port: '7788', removeSteamApi: false }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), []);
      assert.strictEqual(recorder.state.report?.status.port, 7788);
      assert.strictEqual(config().get('createIngame.port'), 7788);
      assert.strictEqual(recorder.state.settingPort, 7788);
    } finally {
      await config().update('createIngame.port', undefined, vscode.ConfigurationTarget.Global);
      game.remove();
    }
  });

  it('should report a form that cannot be applied without running greyhack-setup', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame([]);
    const recorder = new SessionRecorder();

    try {
      await recorder.session.receive({ type: 'ready' });
      await recorder.session.receive({
        type: 'apply',
        form: { bepinex: { kind: 'remove' }, hook: { kind: 'release' }, port: '7777', removeSteamApi: false }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), [
        { type: 'failure', message: "The message hook needs BepInEx, which won't be installed." }
      ]);
      assert.deepStrictEqual(recorder.getEvents('progress'), []);
    } finally {
      game.remove();
    }
  });

  it("should show why it is unavailable where greyhack-setup can't run", async function () {
    if (!RUNS_WEB_ASSEMBLY) this.skip();

    const window = new ErrorMessageStub();

    try {
      await vscode.commands.executeCommand('greybel.setupGame');
      await waitFor('the error message', () => window.errors.length === 1);

      assert.ok(
        /^Setting up Grey Hack needs greyhack-setup, which can't run on this system \(.+\)\.$/.test(window.errors[0]!),
        window.errors[0]
      );
    } finally {
      window.restore();
    }
  });
});

import * as assert from 'assert';
import * as vscode from 'vscode';

import { ENTRY, waitForFiles } from './support/build';
import { isSyntaxOff, readManifest, readObfuscation, removeManifest, writeManifest } from './support/project';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe("the project's greybel.json", function () {
  this.timeout(TIMEOUT);

  const settings = () => vscode.workspace.getConfiguration('greybel', fixture(ENTRY));
  const workspaceValue = (key: string) => settings().inspect(key)?.workspaceValue;
  const awaitSettingsSync = () =>
    waitFor(
      'the workspace settings of autoCompile: false and installer.active: false',
      () => workspaceValue('autoCompile') === false && workspaceValue('transpiler.installer.active') === false
    );

  const workspaceSettingKeys = [
    'transpiler.obfuscation',
    'interpreter.seed',
    'autoCompile',
    'transpiler.installer.active',
    'rootFile'
  ];

  // After an interrupted run, a fixture workspace setting can retain its value. Updating a setting to that value fires
  // no change event, so synchronization does not run.
  before(async () => {
    await removeManifest();

    for (const key of workspaceSettingKeys)
      await settings().update(key, undefined, vscode.ConfigurationTarget.Workspace);
  });

  afterEach(async () => {
    await removeManifest();
    await waitFor('the synchronized workspace settings to be cleared', () =>
      workspaceSettingKeys.every((key) => workspaceValue(key) === undefined)
    );
    await vscode.workspace.fs.delete(fixture('dist'), { recursive: true }).then(undefined, () => undefined);
  });

  it("should get the workspace's settings, and lose them with them", async () => {
    await settings().update('transpiler.obfuscation', true, vscode.ConfigurationTarget.Workspace);

    await waitFor(
      'build.obfuscation: true in greybel.json',
      async () => readObfuscation(await readManifest()) === true
    );

    await settings().update('transpiler.obfuscation', undefined, vscode.ConfigurationTarget.Workspace);

    await waitFor(
      'build.obfuscation to leave greybel.json',
      async () => readObfuscation(await readManifest()) === undefined
    );
  });

  it('should write the booleans of greybel.syntax as booleans', async () => {
    await settings().update('syntax', { ternary: false }, vscode.ConfigurationTarget.Workspace);

    try {
      await waitFor('syntax.ternary: false in greybel.json', async () => isSyntaxOff(await readManifest(), 'ternary'));
    } finally {
      await settings().update('syntax', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });

  it('should give its settings to the workspace, and take them away with them', async () => {
    await writeManifest({ run: { seed: 'synced' } });

    await waitFor(
      'the workspace setting interpreter.seed: synced',
      () => workspaceValue('interpreter.seed') === 'synced'
    );
    assert.deepStrictEqual(await readManifest(), { run: { seed: 'synced' } });

    await writeManifest({});

    await waitFor(
      'the workspace setting interpreter.seed to be cleared',
      () => workspaceValue('interpreter.seed') === undefined
    );
  });

  it('should keep every entry when the setting shows only the first', async () => {
    await writeManifest({ entries: ['main.src', 'tests.src'] });
    await waitFor('the workspace setting rootFile: main.src', () => workspaceValue('rootFile') === 'main.src');

    await settings().update('interpreter.seed', 'after', vscode.ConfigurationTarget.Workspace);
    await waitFor('greybel.json with run.seed: after', async () =>
      JSON.stringify(await readManifest()).includes('"seed":"after"')
    );

    assert.deepStrictEqual(await readManifest(), { entries: ['main.src', 'tests.src'], run: { seed: 'after' } });
  });

  it('should build as it says', async () => {
    await writeManifest({ build: { output: 'dist', autoCompile: false, installer: { active: false } } });
    await awaitSettingsSync();

    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));

    const entries = await waitForFiles(fixture('dist'), 3);

    assert.deepStrictEqual(entries.sort(), ['.greybel-source-maps.json', 'entry.src', 'lib.src']);
  });

  it('should build with the settings of the selected profile', async () => {
    await writeManifest({
      build: { autoCompile: false, installer: { active: false } },
      profiles: { release: { build: { output: 'release' } } }
    });
    await awaitSettingsSync();
    await settings().update('profile', 'release', vscode.ConfigurationTarget.Workspace);

    try {
      await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));

      const entries = await waitForFiles(fixture('release'), 3);

      assert.deepStrictEqual(entries.sort(), ['.greybel-source-maps.json', 'entry.src', 'lib.src']);
      assert.deepStrictEqual(((await readManifest()) as { profiles?: unknown }).profiles, {
        release: { build: { output: 'release' } }
      });
    } finally {
      await settings().update('profile', undefined, vscode.ConfigurationTarget.Workspace);
      await vscode.workspace.fs.delete(fixture('release'), { recursive: true }).then(undefined, () => undefined);
    }
  });
});

import * as assert from 'assert';
import { SourceMapIndex } from 'greybel-builder';
import { JsonReader } from 'typecast-json';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import { editorWith, ENTRY, OUTPUT, PACK_IMAGE, waitForFiles } from './support/build';
import { removeManifest, writeManifest } from './support/project';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture, waitFor } from './support/workspace';

describe('building and transforming in the builder', function () {
  this.timeout(TIMEOUT);

  before(async () => {
    const config = vscode.workspace.getConfiguration('greybel');

    await config.update('transpiler.buildType', 'Default', vscode.ConfigurationTarget.Workspace);
    await config.update('transpiler.installer.active', true, vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    const config = vscode.workspace.getConfiguration('greybel');

    await config.update('transpiler.buildType', undefined, vscode.ConfigurationTarget.Workspace);
    await config.update('transpiler.installer.active', undefined, vscode.ConfigurationTarget.Workspace);
    await removeManifest();
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
  });

  it("should beautify the editor's code", async () => {
    const editor = await editorWith('a=1\nif a==1 then print("one")');
    const edit = new Promise<void>((resolve) => {
      const listener = vscode.workspace.onDidChangeTextDocument(({ document }) => {
        if (document !== editor.document) return;
        listener.dispose();
        resolve();
      });
    });

    await vscode.commands.executeCommand('greybel.beautify.write');
    await edit;

    assert.strictEqual(editor.document.getText(), 'a = 1\nif a == 1 then print("one")');
  });

  it('should build a file with the files it imports, and its installer', async () => {
    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));

    const output = fixture(`${OUTPUT}`);
    const entries = await waitForFiles(output, 4);
    const read = async (name: string) =>
      new TextDecoder().decode(await vscode.workspace.fs.readFile(vscode.Uri.joinPath(output, name)));
    const main = await read('entry.src');
    const sourceMaps = SourceMapIndex.readJson(
      JsonReader.parse(await read('.greybel-source-maps.json'), { validates: true })
    );

    assert.deepStrictEqual(entries.sort(), ['.greybel-source-maps.json', 'entry.src', 'installer0.src', 'lib.src']);
    assert.deepStrictEqual(Object.keys(sourceMaps.files).sort(), ['entry.src', 'lib.src']);
    assert.ok(
      sourceMaps.files['lib.src']!.sources.some((source) => source.endsWith('/lib.src')),
      JSON.stringify(sourceMaps.files['lib.src'])
    );

    assert.ok(/import_code\("\/root\/[^"]*\/lib\.src"\)/.test(main), main);

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const first = features.jobs.records[0]!;

    assert.strictEqual(first.kind, 'build');
    assert.strictEqual(first.details.find((detail) => detail.label === 'Entries')?.value, ENTRY);
    assert.strictEqual(first.details.find((detail) => detail.label === 'Files')?.value, 'entry.src, lib.src');
    assert.ok(/^\d+ characters$/.test(first.details.find((detail) => detail.label === 'Largest file')?.value ?? ''));
    assert.strictEqual(first.details.find((detail) => detail.label === 'Installer files')?.value, 'installer0.src');
    assert.deepStrictEqual(first.rerun, { kind: 'build', entry: fixture(ENTRY).toString(), profile: undefined });

    await features.controlCenter.rerun(first.id);

    const second = features.jobs.records[0]!;

    assert.notStrictEqual(second.id, first.id);
    assert.strictEqual(second.outcome, 'success');
    assert.deepStrictEqual(second.rerun, first.rerun);
  });

  it('should build on a change while watching, also once watching is turned off and on again', async () => {
    const config = vscode.workspace.getConfiguration('greybel');
    const lib = fixture('project/lib.src');
    const text = await vscode.workspace.fs.readFile(lib);

    await writeManifest({ entries: [ENTRY] });
    await openFixture(ENTRY);

    try {
      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await config.update('transpiler.watch', false, vscode.ConfigurationTarget.Workspace);
      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
      await vscode.workspace.fs.writeFile(lib, text);

      assert.deepStrictEqual((await waitForFiles(fixture(OUTPUT), 4)).sort(), [
        '.greybel-source-maps.json',
        'entry.src',
        'installer0.src',
        'lib.src'
      ]);
    } finally {
      await config.update('transpiler.watch', undefined, vscode.ConfigurationTarget.Workspace);
      await removeManifest();
    }
  });

  it('should build a watched pack project once for a change', async () => {
    const config = vscode.workspace.getConfiguration('greybel');
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const lib = fixture('project/lib.src');
    const text = await vscode.workspace.fs.readFile(lib);
    const listBuilds = () => features.jobs.records.filter((record) => record.kind === 'build');

    await vscode.workspace.fs.writeFile(fixture('pack/art/a.png'), PACK_IMAGE);
    await vscode.workspace.fs.writeFile(fixture('pack/palette.txt'), new TextEncoder().encode('0000ff ff0000'));
    await writeManifest({
      entries: [ENTRY],
      build: {
        pack: [
          {
            files: ['pack/art/*.png'],
            palette: 'pack/palette.txt',
            output: 'art.pak',
            module: 'pack/art.src',
            firstImage: 40,
            level: 9
          }
        ]
      }
    });
    await openFixture(ENTRY);

    try {
      await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
      await waitForFiles(fixture('pack'), 3);

      const firstId = listBuilds()[0]!.id;

      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await vscode.workspace.fs.writeFile(lib, text);
      await waitFor('a watched build', () => listBuilds().some((record) => record.id > firstId && record.outcome));
      await new Promise((resolve) => setTimeout(resolve, 3000));

      assert.deepStrictEqual(
        listBuilds()
          .filter((record) => record.id > firstId)
          .map((record) => record.outcome),
        ['success']
      );
    } finally {
      await config.update('transpiler.watch', undefined, vscode.ConfigurationTarget.Workspace);
      await removeManifest();
      await vscode.workspace.fs.delete(fixture('pack'), { recursive: true }).then(undefined, () => undefined);
    }
  });
});

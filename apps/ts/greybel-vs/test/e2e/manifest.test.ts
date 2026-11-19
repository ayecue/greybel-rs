import * as assert from 'assert';
import * as vscode from 'vscode';

import { FOLDER, read, stubReplacePrompt, write } from './support/new-manifest';
import { TIMEOUT, fixture } from './support/workspace';

describe('creating greybel.json', function () {
  this.timeout(TIMEOUT);

  afterEach(async () => {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.workspace.fs.delete(fixture(FOLDER), { recursive: true }).then(undefined, () => undefined);
  });

  it("should start a folder's greybel.json with its main file as the entry", async () => {
    await write('main.src', 'print 1');
    await write('lib.src', 'x = 1');

    await vscode.commands.executeCommand('greybel.createManifest', fixture(FOLDER));

    assert.deepStrictEqual(JSON.parse(await read('greybel.json')), {
      $schema: 'https://documentation.greyscript.org/greybel.schema.json',
      entries: ['main.src'],
      run: { seed: 'test' }
    });
    assert.strictEqual(
      vscode.window.activeTextEditor?.document.uri.toString(),
      fixture(`${FOLDER}/greybel.json`).toString()
    );
  });

  it('should replace an existing greybel.json only once that is confirmed', async () => {
    await write('main.src', 'print 1');
    await write('greybel.json', '{}');

    const prompts = await stubReplacePrompt(undefined, () =>
      vscode.commands.executeCommand('greybel.createManifest', fixture(FOLDER))
    );

    assert.deepStrictEqual(prompts, [`${FOLDER}/greybel.json already exists. Replace it?`]);
    assert.strictEqual(await read('greybel.json'), '{}');

    await stubReplacePrompt('Replace', () => vscode.commands.executeCommand('greybel.createManifest', fixture(FOLDER)));

    assert.deepStrictEqual(JSON.parse(await read('greybel.json')).entries, ['main.src']);
  });
});

import * as assert from 'assert';
import { createServer } from 'http';
import * as vscode from 'vscode';

import { SharePath } from '../../src/commands/share/paths';
import { SERVICE_PORT, SERVICE_URL } from './support/share';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe('sharing a file', function () {
  this.timeout(TIMEOUT);

  it('should compare drive letters without case and use relative file names', () => {
    const folder = vscode.Uri.parse('file:///c%3A/p');
    const main = vscode.Uri.parse('file:///C:/p/src/main.src');
    const lib = vscode.Uri.parse('file:///c%3A/p/lib/util.src');

    assert.strictEqual(SharePath.findBase([main, lib], folder), folder);
    assert.strictEqual(SharePath.getRelativePath(folder, main), 'src/main.src');

    const base = SharePath.findBase([main, lib], vscode.Uri.parse('file:///c%3A/other'));

    assert.strictEqual(base.path, '/c:/p');
    assert.strictEqual(SharePath.getRelativePath(base, main), 'src/main.src');
    assert.strictEqual(SharePath.getRelativePath(base, lib), 'lib/util.src');
  });

  it('should reject files without a common folder', () => {
    const first = vscode.Uri.parse('file:///C:/p/main.src');
    const second = vscode.Uri.parse('file:///D:/p/lib.src');

    assert.throws(() => SharePath.findBase([first, second], vscode.Uri.parse('file:///c%3A/p')), /no common folder/);
  });

  it('should post the file with its imports as a workspace and copy its link', async function () {
    if (process.env.EDITOR_SERVICE_URL !== SERVICE_URL) this.skip();

    const bodies: unknown[] = [];
    const server = createServer((request, response) => {
      let body = '';

      request.on('data', (chunk: Buffer) => (body += chunk.toString()));
      request.on('end', () => {
        bodies.push({ url: request.url, json: JSON.parse(body) as unknown });
        response.setHeader('Content-Type', 'application/json');
        response.end(JSON.stringify({ id: 'a3f2c4d1-0000-4000-8000-000000000003' }));
      });
    });

    await new Promise<void>((resolve) => server.listen(SERVICE_PORT, '127.0.0.1', resolve));

    try {
      const main = await vscode.workspace.openTextDocument(fixture('main.src'));
      const greet = await vscode.workspace.openTextDocument(fixture('lib/greet.src'));

      void vscode.commands.executeCommand('greybel.share', fixture('main.src'));
      await waitFor('the share request', () => bodies.length === 1);
      assert.deepStrictEqual(bodies[0], {
        url: '/workspaces',
        json: { entry: 'main.src', files: { 'main.src': main.getText(), 'lib/greet.src': greet.getText() } }
      });
      await waitFor('the link in the clipboard', async () =>
        (await vscode.env.clipboard.readText()).endsWith('?id=a3f2c4d1-0000-4000-8000-000000000003')
      );
    } finally {
      server.close();
    }
  });
});

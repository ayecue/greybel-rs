import * as vscode from 'vscode';

import { waitFor } from './workspace';

export const ENTRY = 'project/entry.src';

export const OUTPUT = 'build';

export const PACK_IMAGE = Uint8Array.from(
  atob('iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAADUlEQVR4nGP4zwAE/wEHAAH/4iOeWQAAAABJRU5ErkJggg=='),
  (character) => character.charCodeAt(0)
);

export async function editorWith(content: string): Promise<vscode.TextEditor> {
  const document = await vscode.workspace.openTextDocument({ language: 'greyscript', content });

  return vscode.window.showTextDocument(document);
}

export async function waitForFiles(folder: vscode.Uri, count: number): Promise<string[]> {
  const read = () =>
    vscode.workspace.fs.readDirectory(folder).then(
      (listing) => listing.map(([name]) => name),
      () => [] as string[]
    );
  let entries: string[] = [];

  await waitFor(
    `${count} files in ${vscode.workspace.asRelativePath(folder)}`,
    async () => (entries = await read()).length >= count,
    () => `it holds ${entries.length === 0 ? 'nothing' : entries.join(', ')}`
  );

  return entries;
}

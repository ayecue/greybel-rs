import * as vscode from 'vscode';

import { fixture } from './workspace';

/** A folder of the fixture workspace without a greybel.json, removed after each test. */
export const FOLDER = 'new-project';

type Window = typeof vscode.window;

export async function write(path: string, text: string): Promise<void> {
  await vscode.workspace.fs.writeFile(fixture(`${FOLDER}/${path}`), new TextEncoder().encode(text));
}

export async function read(path: string): Promise<string> {
  return new TextDecoder().decode(await vscode.workspace.fs.readFile(fixture(`${FOLDER}/${path}`)));
}

/** Stubs the replace confirmation with `response` while `run` executes, and returns the displayed prompts. */
export async function stubReplacePrompt(response: string | undefined, run: () => Thenable<unknown>): Promise<string[]> {
  const window = vscode.window as { -readonly [K in keyof Window]: Window[K] };
  const original = window.showWarningMessage;
  const prompts: string[] = [];

  window.showWarningMessage = (async (message: string) => {
    prompts.push(message);

    return response;
  }) as Window['showWarningMessage'];

  try {
    await run();
  } finally {
    window.showWarningMessage = original;
  }

  return prompts;
}

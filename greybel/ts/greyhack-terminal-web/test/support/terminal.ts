import { readFileSync } from 'node:fs';

import { inject } from 'vitest';

const COMMANDS = JSON.parse(
  readFileSync(`${inject('rust')}/greybel-terminal-extension/tests/fixtures/commands.json`, 'utf8')
) as {
  batches: { name: string; line: string }[];
};

function getBatchLine(name: string): string {
  const batch = COMMANDS.batches.find((candidate) => candidate.name === name);

  if (!batch) throw new Error(`Unknown terminal command fixture: ${name}`);

  return batch.line;
}

export const CASE_INDICES = [0, 24, 25, 29];

export const MEAN = 0.2;
export const OVER_LIMIT = 0.002;

export const CANVAS_COMMANDS = getBatchLine('a red and a green pixel at 1.5 UI pixels each');
// The scene's scale is a decimal number on the line: 1.5 UI pixels per scene pixel, made 16.
export const LARGE_CANVAS_COMMANDS = CANVAS_COMMANDS.replace(',1.5,', ',16,');
export const DOCK_AT_BOTTOM = getBatchLine('dock at the bottom');
// A change that draws nothing new, then a show, so the show makes a new frame.
export const TINT_AND_SHOW = getBatchLine('a white tint and a show');

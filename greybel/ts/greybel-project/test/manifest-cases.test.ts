import { readFileSync } from 'node:fs';

import { describe, expect, test } from 'vitest';
import { URI, Utils } from 'vscode-uri';

import { ManifestText, Project } from '../src/index.js';

interface ManifestCase {
  readonly name: string;
  readonly files: Readonly<Record<string, string>>;
  readonly profile: string | null;
  readonly result: unknown;
}

const cases = JSON.parse(
  readFileSync(new URL('./manifest-cases.json', import.meta.url), 'utf8')
) as readonly ManifestCase[];
const folder = URI.parse('file:///project/');

async function readCase({ files, profile }: ManifestCase): Promise<unknown> {
  const read = (uri: URI) =>
    Promise.resolve(uri.path.startsWith('/project/') ? files[uri.path.slice('/project/'.length)] : undefined);

  try {
    const project = await Project.open(Utils.joinPath(folder, 'main.src'), {
      folder,
      read,
      profile: profile ?? undefined
    });

    return {
      root: project.root?.toString() ?? null,
      manifest: JSON.parse(ManifestText.write(project.manifest)),
      buildVariables: project.buildVariables,
      runVariables: project.runVariables
    };
  } catch {
    return { error: true };
  }
}

describe('greybel.json cases of greybel-project in Rust', () => {
  test.each(cases)('should read $name as Rust does', async (manifestCase) => {
    expect(await readCase(manifestCase)).toEqual(manifestCase.result);
  });
});

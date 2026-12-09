import { readFileSync } from 'node:fs';

import { ServiceScope, ToolchainRequest } from 'greybel-daemon-client/web';
import { describe, expect, it } from 'vitest';

import { WorldServiceDescription } from '../src/index.js';

/** Mirrors the Rust `WorldService` test's `world-services.json`. */
interface WorldServiceFixture {
  readonly name: string;
  readonly seed: string;
  readonly worlds: string | null;
  readonly idleTimeout: number;
  readonly key: string;
  readonly program: string;
  readonly toolchain: string | null;
  readonly arguments: string[];
  readonly title: string;
  readonly endpointArgument: string | null;
  readonly scope: 'shared' | 'task';
}

const FIXTURES = JSON.parse(
  readFileSync(new URL('./world-services.json', import.meta.url), 'utf8')
) as WorldServiceFixture[];

describe('the world services', () => {
  it.each(FIXTURES.map((fixture) => [fixture.name, fixture] as const))(
    'should describe the %s world service as the Rust client does',
    (_, fixture) => {
      const description = new WorldServiceDescription({
        toolchain: new ToolchainRequest({ version: '1.2.3' }),
        worlds: fixture.worlds ?? undefined,
        idleTimeout: fixture.idleTimeout
      });
      const service =
        fixture.scope === 'task'
          ? description.createPrivateServiceUse(fixture.seed)
          : description.createServiceUse(fixture.seed);

      expect({
        key: service.key,
        program: service.task.program,
        toolchain: service.task.toolchain?.version ?? null,
        arguments: [...service.task.arguments],
        title: service.task.title,
        endpointArgument: service.endpointArgument ?? null,
        scope: service.scope === ServiceScope.Task ? 'task' : 'shared'
      }).toEqual({
        key: fixture.key,
        program: fixture.program,
        toolchain: fixture.toolchain,
        arguments: fixture.arguments,
        title: fixture.title,
        endpointArgument: fixture.endpointArgument,
        scope: fixture.scope
      });
    }
  );
});

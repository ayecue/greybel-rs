import { fileURLToPath } from 'node:url';
import { defaultClientConditions, defaultServerConditions } from 'vite';
import { defineConfig, type ViteUserConfig } from 'vitest/config';

export type FolderTable = Readonly<Record<string, URL>>;

export function createVitestConfig(folders: FolderTable): ViteUserConfig {
  return defineConfig({
    resolve: { conditions: ['source', ...defaultClientConditions] },
    ssr: { resolve: { conditions: ['source', ...defaultServerConditions] } },
    test: {
      // Browser suites start Chromium and WebAssembly workers, which take far longer on busy or emulated machines; a
      // poll gets half a test's time, so a failed poll reports its condition before the test times out.
      testTimeout: 60_000,
      hookTimeout: 60_000,
      expect: { poll: { timeout: 30_000 } },
      provide: Object.fromEntries(Object.entries(folders).map(([name, url]) => [name, fileURLToPath(url)]))
    }
  });
}

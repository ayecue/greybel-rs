import { defineConfig } from '@vscode/test-cli';
import { cpSync, mkdirSync, mkdtempSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { join, resolve } from 'path';

const EXTENSION = resolve(import.meta.dirname);

/**
 * Non-executable dist/bin placeholders force the WebAssembly fallback; dist/ and the desktop tests are copied because
 * VS Code resolves them by real path.
 */
function createExtensionWithoutNativePrograms() {
  // Inside this folder, where the test runner finds the copied tests, and webviews load the copy's resources.
  const copy = join(EXTENSION, '.vscode-test', 'webassembly-extension');

  rmSync(copy, { recursive: true, force: true });
  mkdirSync(copy, { recursive: true });

  // Windows creates junctions without privileges, but no file symlinks.
  for (const entry of readdirSync(EXTENSION, { withFileTypes: true })) {
    if (entry.name === 'dist' || entry.name === 'out' || entry.name === '.vscode-test') continue;
    if (entry.isDirectory()) symlinkSync(join(EXTENSION, entry.name), join(copy, entry.name), 'junction');
    else cpSync(join(EXTENSION, entry.name), join(copy, entry.name));
  }

  cpSync(join(EXTENSION, 'out', 'test', 'desktop'), join(copy, 'out', 'test', 'desktop'), { recursive: true });

  mkdirSync(join(copy, 'dist', 'bin'), { recursive: true });
  for (const entry of readdirSync(join(EXTENSION, 'dist'))) {
    if (entry !== 'bin') cpSync(join(EXTENSION, 'dist', entry), join(copy, 'dist', entry), { recursive: true });
  }

  for (const entry of readdirSync(join(EXTENSION, 'dist', 'bin'))) {
    writeFileSync(join(copy, 'dist', 'bin', entry), '', { mode: 0o644 });
  }

  return copy;
}

const shared = {
  files: 'out/test/desktop/**/*.test.js',
  workspaceFolder: 'test/e2e/fixture',
  // SwiftShader provides WebGL2 on GPU-less CI runners; `=true` stops VS Code from reading the workspace folder as
  // the switch's value.
  launchArgs: [
    '--disable-extensions',
    '--disable-gpu',
    '--use-angle=swiftshader',
    '--disable-backgrounding-occluded-windows',
    '--disable-renderer-backgrounding',
    '--enable-unsafe-swiftshader=true'
  ],
  mocha: { ui: 'bdd', timeout: 60_000 }
};

export default defineConfig([
  {
    ...shared,
    label: 'desktop',
    // Isolate test world saves and the test daemon's token from the developer's.
    env: {
      GREYBEL_WORLDS: mkdtempSync(join(tmpdir(), 'greybel-worlds-')),
      // A fixed folder, so a later run can reuse an earlier run's test daemon until its idle timeout.
      GREYBEL_DAEMON_FOLDER: join(tmpdir(), 'greybel-vs-test-daemon')
    }
  },
  {
    ...shared,
    label: 'desktop-webassembly',
    files: '.vscode-test/webassembly-extension/out/test/desktop/**/*.test.js',
    extensionDevelopmentPath: createExtensionWithoutNativePrograms(),
    env: { GREYBEL_TEST_WEB_ASSEMBLY: '1' }
  }
]);

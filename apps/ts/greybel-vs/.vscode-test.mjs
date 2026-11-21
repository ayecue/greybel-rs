import { defineConfig } from '@vscode/test-cli';
import { cpSync, mkdirSync, mkdtempSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { join, resolve } from 'path';

const EXTENSION = resolve(import.meta.dirname);

/**
 * Creates an extension copy with non-executable dist/bin placeholders to force the WebAssembly fallback. Copies
 * dist/ and the desktop tests because VS Code resolves extension identity and test stubs by real path; symlinks the
 * other files.
 */
function createExtensionWithoutNativePrograms() {
  // Inside this folder, where the test runner finds the copied tests, and webviews load the copy's resources.
  const copy = join(EXTENSION, '.vscode-test', 'webassembly-extension');

  rmSync(copy, { recursive: true, force: true });
  mkdirSync(copy, { recursive: true });

  for (const entry of readdirSync(EXTENSION)) {
    if (entry !== 'dist' && entry !== 'out' && entry !== '.vscode-test')
      symlinkSync(join(EXTENSION, entry), join(copy, entry));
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
  // Software WebGL2 (SwiftShader) for the terminal webview, as on CI's GPU-less runners, where Chromium blocklists
  // WebGL2 otherwise. `=true` keeps VS Code from reading the workspace folder after it as the switch's value.
  launchArgs: ['--disable-extensions', '--disable-gpu', '--use-angle=swiftshader', '--enable-unsafe-swiftshader=true'],
  mocha: { ui: 'bdd', timeout: 60_000 }
};

export default defineConfig([
  {
    ...shared,
    label: 'desktop',
    // Isolate test world saves and the test daemon's token from the developer's.
    env: {
      GREYBEL_WORLDS: mkdtempSync(join(tmpdir(), 'greybel-worlds-')),
      // A fixed folder, so a later run can use the test daemon an earlier run left until its idle timeout.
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

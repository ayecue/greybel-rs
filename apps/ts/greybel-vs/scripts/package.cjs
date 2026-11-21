// Packages the one universal extension for every VS Code platform and VS Code for the Web: JavaScript and the
// WebAssembly programs, no native ones. The desktop extension runs the greybel program of the toolchain store,
// which it downloads when the user agrees. SHARED, WEB and DESKTOP generate the vsce ignore file.
const { execFileSync } = require('node:child_process');
const { mkdirSync, readdirSync, writeFileSync } = require('node:fs');
const { join, resolve } = require('node:path');

const ROOT = resolve(__dirname, '..');
const VSCE = require.resolve('@vscode/vsce/vsce');
/** Where README.md's relative links point on the Marketplace and Open VSX pages. */
const CONTENT_URL = 'https://github.com/ayecue/greybel-rs/blob/main/apps/ts/greybel-vs';
const IMAGES_URL = 'https://github.com/ayecue/greybel-rs/raw/main/apps/ts/greybel-vs';

/** Files every package carries; vsce adds package.json itself. */
const SHARED = [
  'README.md',
  'CHANGELOG.md',
  'LICENSE',
  'icon.png',
  'icons/**',
  'snippets.json',
  'themes/grey-hack-color-theme.json',
  'schemas/greybel.schema.json',
  'dist/extension.js',
  'dist/extension.browser.js',
  'dist/greyscript.tmLanguage.json',
  'dist/greyscript-signature.tmLanguage.json',
  'dist/greyscriptLanguageConfig.json',
  'dist/api-reference.js',
  'dist/api-reference.wasm',
  'dist/preview.js',
  'dist/preview.wasm',
  'dist/control-center.js',
  'dist/control-center.css',
  'dist/codicon.ttf'
];
const WEB = [
  'dist/daemon-web.js',
  'dist/daemon-web.wasm',
  'dist/lsp-web.js',
  'dist/lsp-web.wasm',
  'dist/runtime-web.js',
  'dist/runtime-web.wasm',
  'dist/world-web.js',
  'dist/world-web.wasm',
  'dist/builder-web.js',
  'dist/builder-web.wasm'
];
const DESKTOP = ['dist/node-worker-scope.js'];
/** Files of dist the package leaves out: the toolchain's programs of development builds. */
const DEVELOPMENT = ['dist/bin'];

const packaged = new Set([...SHARED, ...WEB, ...DESKTOP, ...DEVELOPMENT]);
const unlisted = readdirSync(join(ROOT, 'dist'))
  .map((file) => `dist/${file}`)
  .filter((file) => !packaged.has(file) && !file.endsWith('.map'));

if (unlisted.length > 0) {
  throw new Error(`dist has files no list of scripts/package.cjs names: ${unlisted.join(', ')}`);
}

const ignoreFile = join(ROOT, 'out', 'package', 'universal.vscodeignore');
mkdirSync(join(ROOT, 'out', 'package'), { recursive: true });
writeFileSync(ignoreFile, ['**', ...[...SHARED, ...WEB, ...DESKTOP].map((file) => `!${file}`)].join('\n'));

execFileSync(
  process.execPath,
  [
    VSCE,
    'package',
    '--no-dependencies',
    '--ignoreFile',
    ignoreFile,
    '--baseContentUrl',
    CONTENT_URL,
    '--baseImagesUrl',
    IMAGES_URL
  ],
  {
    cwd: ROOT,
    stdio: 'inherit'
  }
);

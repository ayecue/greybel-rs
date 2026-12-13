const esbuild = require('esbuild');
const { readdirSync } = require('fs');
const { join } = require('path');
const { TypeportPackages } = require('./typeport-packages.cjs');

const FOLDER = './test/unit';

esbuild
  .build({
    entryPoints: readdirSync(FOLDER)
      .filter((name) => name.endsWith('.test.ts'))
      .map((name) => join(FOLDER, name)),
    bundle: true,
    plugins: [TypeportPackages.PLUGIN],
    format: 'cjs',
    target: 'ES2022',
    platform: 'node',
    sourcemap: true,
    jsx: 'automatic',
    jsxImportSource: 'preact',
    outdir: 'out/test/unit',
    alias: { vscode: './test/unit/support/vscode.ts' }
  })
  .catch((err) => {
    console.error('Failed building the unit tests', { err });
    process.exit(1);
  });

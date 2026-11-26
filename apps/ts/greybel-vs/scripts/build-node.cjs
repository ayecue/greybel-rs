const esbuild = require('esbuild');
const dotenv = require('dotenv');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const envObj = dotenv.config().parsed;
// greybel-cli is released together with the extension.
const toolchainVersion = readFileSync(resolve(__dirname, '../../../rs/greybel-cli/Cargo.toml'), 'utf8').match(
  /^version = "([^"]+)"/m
)[1];

const build = async () => {
  try {
    await esbuild.build({
      entryPoints: ['./out/extension.js'],
      bundle: true,
      outfile: 'dist/extension.js',
      globalName: 'greyscript',
      sourcemap: false,
      minify: true,
      minifyWhitespace: true,
      minifyIdentifiers: true,
      minifySyntax: true,
      target: 'ESNext',
      platform: 'node',
      // ES modules first: jsonc-parser's CommonJS build loads its parts with requires esbuild can't follow.
      mainFields: ['module', 'main'],
      format: 'cjs',
      treeShaking: true,
      external: ['vscode'],
      define: {
        'process.env.NODE_ENV': '"production"',
        'process.env.GREYBEL_TOOLCHAIN_VERSION': JSON.stringify(toolchainVersion),
        ...Object.entries(envObj).reduce((result, [key, value]) => {
          result[`process.env.${key}`] = JSON.stringify(process.env[key] ?? value);
          return result;
        }, {})
      }
    });
    await esbuild.build({
      entryPoints: ['./out/launcher/web-assembly/node-worker-scope.js'],
      bundle: true,
      outfile: 'dist/node-worker-scope.js',
      minify: true,
      target: 'ESNext',
      platform: 'node',
      format: 'cjs'
    });
  } catch (err) {
    console.error('Failed building project', { err });
    process.exit(1);
  }
};

build();

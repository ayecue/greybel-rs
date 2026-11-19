const esbuild = require('esbuild');
const dotenv = require('dotenv');
const envObj = dotenv.config().parsed;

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
      format: 'cjs',
      treeShaking: true,
      external: ['vscode'],
      define: {
        'process.env.NODE_ENV': '"production"',
        ...Object.entries(envObj).reduce((result, [key, value]) => {
          result[`process.env.${key}`] = JSON.stringify(process.env[key] ?? value);
          return result;
        }, {})
      }
    });
    // The scope NodeWorker runs web worker scripts in, on systems where the native programs can't run.
    await esbuild.build({
      entryPoints: ['./out/launcher/node-worker-scope.js'],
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

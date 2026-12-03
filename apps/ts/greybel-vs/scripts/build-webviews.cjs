const esbuild = require('esbuild');
const dotenv = require('dotenv');

const { GREYBEL_DOCUMENTATION_URL = '' } = dotenv.config().parsed ?? {};

esbuild
  .build({
    entryPoints: {
      preview: './src/preview/webview.ts',
      'api-reference': './src/api-reference/webview.ts'
    },
    bundle: true,
    outdir: 'dist',
    format: 'iife',
    platform: 'browser',
    target: 'ES2022',
    minify: true,
    sourcemap: false,
    loader: { '.ttf': 'file' },
    assetNames: '[name]',
    define: {
      'process.env.GREYBEL_DOCUMENTATION_URL': JSON.stringify(GREYBEL_DOCUMENTATION_URL)
    }
  })
  .catch((err) => {
    console.error('Failed building the webviews', { err });
    process.exit(1);
  });

const { version: PREACT_VERSION } = require('preact/package.json');

const preactFromJsDelivr = {
  name: 'preact-from-jsdelivr',
  setup(build) {
    build.onResolve({ filter: /^preact(\/hooks|\/jsx-runtime)?$/ }, ({ path }) => ({
      path: `https://cdn.jsdelivr.net/npm/preact@${PREACT_VERSION}${path.slice('preact'.length)}/+esm`,
      external: true
    }));
  }
};

esbuild
  .build({
    entryPoints: { 'control-center': './src/control-center/webview/main.tsx' },
    bundle: true,
    outdir: 'dist',
    format: 'esm',
    platform: 'browser',
    target: 'ES2022',
    minify: true,
    sourcemap: false,
    jsx: 'automatic',
    jsxImportSource: 'preact',
    loader: { '.ttf': 'file' },
    assetNames: '[name]',
    plugins: [preactFromJsDelivr]
  })
  .catch((err) => {
    console.error('Failed building the control center', { err });
    process.exit(1);
  });

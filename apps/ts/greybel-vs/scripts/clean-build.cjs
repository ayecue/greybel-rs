// Stale files in out shadow folder modules of the same name; dist/bin comes from build-binaries.cjs.
const { existsSync, readdirSync, rmSync } = require('node:fs');
const { join } = require('node:path');

const DIST = join(__dirname, '..', 'dist');
const OUT = join(__dirname, '..', 'out');

rmSync(OUT, { recursive: true, force: true });

for (const entry of existsSync(DIST) ? readdirSync(DIST, { withFileTypes: true }) : []) {
  if (entry.name !== 'bin') rmSync(join(DIST, entry.name), { recursive: true, force: true });
}

export { BuildMode } from 'greybel-project';
export type { Manifest, TerminalLineLimits } from 'greybel-project';

/** `run.seed` of `MANIFEST_TEMPLATE`. */
export const DEFAULT_SEED = 'test';

/** Also applies while the project has no `greybel.json`. */
export const MANIFEST_TEMPLATE = `{
  "run": {
    "seed": "${DEFAULT_SEED}",
    "params": []
  },
  "build": {
    "mode": "Uglify"
  },
  "profiles": {}
}
`;

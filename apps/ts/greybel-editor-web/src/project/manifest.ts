import { Manifest } from 'greybel-project';

export { BuildMode } from 'greybel-project';
export type { Manifest, TerminalLineLimits } from 'greybel-project';

/** `run.seed` of a project without `greybel.json`. */
export const DEFAULT_SEED = new Manifest({}).run.seed;

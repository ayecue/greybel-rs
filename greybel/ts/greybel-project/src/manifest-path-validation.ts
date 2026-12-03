import type { BuildSettings, Manifest, VariableSettings } from './manifest.generated.js';
import { ManifestError } from './manifest-error.js';
import { ProfileChain } from './profile-chain.js';

/** Project-relative paths of `greybel.json` use `/` and no drive letter, so a project works on every machine. */
export class ManifestPathValidation {
  readonly #manifest: Manifest;

  constructor(manifest: Manifest) {
    this.#manifest = manifest;
  }

  /** Checks the settings and every profile's settings; throws a `ManifestError` for the first path that isn't portable. */
  verify(): void {
    ManifestPathValidation.#verifyManifest(this.#manifest, '');

    for (const name of Object.keys(this.#manifest.profiles)) {
      ManifestPathValidation.#verifyManifest(new ProfileChain(this.#manifest, name).apply(), `profiles.${name}.`);
    }
  }

  static #verifyManifest(manifest: Manifest, prefix: string): void {
    if (prefix === '') {
      ManifestPathValidation.#verifyList('entries', manifest.entries);
      ManifestPathValidation.#verifyPath('exclude', manifest.exclude);
    }

    ManifestPathValidation.#verifyBuild(manifest.build, prefix);
    ManifestPathValidation.#verifyVariables(manifest.run.variables, `${prefix}run.variables`);
  }

  static #verifyBuild(build: BuildSettings, prefix: string): void {
    ManifestPathValidation.#verifyPath(`${prefix}build.output`, build.output);

    if (build.outputName !== null) ManifestPathValidation.#verifyPath(`${prefix}build.outputName`, build.outputName);

    ManifestPathValidation.#verifyList(`${prefix}build.assets.files`, build.assets.files);
    ManifestPathValidation.#verifyList(`${prefix}build.assets.exclude`, build.assets.exclude);
    ManifestPathValidation.#verifyVariables(build.variables, `${prefix}build.variables`);
  }

  static #verifyVariables(variables: VariableSettings, field: string): void {
    ManifestPathValidation.#verifyList(`${field}.files`, variables.files);
  }

  static #verifyList(field: string, paths: string[]): void {
    paths.forEach((path, index) => ManifestPathValidation.#verifyPath(`${field}[${index}]`, path));
  }

  static #verifyPath(field: string, path: string): void {
    if (path.includes('\\')) {
      throw new ManifestError(`${field} "${path}": greybel.json paths are separated by "/", also on Windows`);
    }

    if (/^[A-Za-z]:/.test(path)) {
      throw new ManifestError(
        `${field} "${path}": greybel.json paths are relative to the project folder, without a drive letter`
      );
    }
  }
}

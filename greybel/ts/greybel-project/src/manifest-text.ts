import { BODY } from 'typedef-core';
import { JsonDecodeError, JsonReader, JsonValidationError, JsonWriter } from 'typecast-json';

import { BuildSettings, Manifest } from './manifest.generated.js';
import { ManifestError, ProfileError } from './manifest-error.js';
import { ProfileChain } from './profile-chain.js';

/** The text of a `greybel.json`, which `read` turns into its settings as greybel-project in Rust does. */
export class ManifestText {
  readonly #text: string;

  constructor(text: string) {
    this.#text = text;
  }

  /**
   * The settings: omitted ones take their defaults, every value is checked against its requirements, an unknown field
   * fails, and the values are normalized as `ManifestText.normalize` describes; every profile must apply. Throws a
   * `ManifestError` at the line and column of the problem.
   */
  read(): Manifest {
    const reader = JsonReader.parse(this.#text, { validates: true, rejectsUnknownFields: true });
    let manifest: Manifest;

    try {
      manifest = Manifest.readJson(reader);
    } catch (error) {
      if (error instanceof JsonDecodeError || error instanceof JsonValidationError) {
        throw new ManifestError(error.message, error.location.line, error.location.column);
      }

      throw error;
    }

    try {
      for (const name of Object.keys(manifest.profiles)) new ProfileChain(manifest, name).verify();
    } catch (error) {
      if (error instanceof ProfileError) throw new ManifestError(error.message);

      throw error;
    }

    return ManifestText.normalize(manifest);
  }

  /** The compact JSON text of `manifest`, as greybel-project in Rust writes it. */
  static write(manifest: Manifest): string {
    const writer = new JsonWriter();

    manifest.writeJson(writer);

    return writer.getText();
  }

  /**
   * `manifest` with its extensions without surrounding whitespace and leading dots, and empty extensions and an empty
   * output name dropped.
   */
  static normalize(manifest: Manifest): Manifest {
    const { outputName } = manifest.build;

    return new Manifest({
      ...manifest[BODY],
      extensions: manifest.extensions
        .map((extension) => extension.trim().replace(/^\.+/, ''))
        .filter((extension) => extension !== ''),
      build: new BuildSettings({
        ...manifest.build[BODY],
        outputName: outputName === null || outputName.trim() === '' ? null : outputName
      })
    });
  }
}

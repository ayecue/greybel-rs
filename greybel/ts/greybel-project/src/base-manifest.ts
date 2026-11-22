import { Manifest } from './manifest.generated.js';

/**
 * The `greybel.json` a new project starts with: its entry files and the simulated world's seed. Other settings use
 * their defaults.
 */
export class BaseManifest {
  readonly entries: readonly string[];

  /** `entries` are build and run paths relative to the project folder. */
  constructor(entries: readonly string[]) {
    this.entries = entries;
  }

  /**
   * The entry of a project folder whose files are named `files`: `main` with an import extension, or else the only
   * file with one. Undefined when neither exists.
   */
  static detectEntry(files: Iterable<string>): string | undefined {
    const { extensions } = new Manifest({});
    const sources = [...files].filter((file) => {
      const dot = file.lastIndexOf('.');

      return dot > 0 && extensions.includes(file.slice(dot + 1));
    });
    const main = extensions.map((extension) => `main.${extension}`).find((name) => sources.includes(name));

    return main ?? (sources.length === 1 ? sources[0] : undefined);
  }

  /** The file's text: pretty-printed JSON ending with a line break. */
  getText(): string {
    const value = { entries: this.entries, run: { seed: new Manifest({}).run.seed } };

    return `${JSON.stringify(value, null, 2)}\n`;
  }
}

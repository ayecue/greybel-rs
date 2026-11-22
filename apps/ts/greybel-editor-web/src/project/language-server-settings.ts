import { ListFormat, ManifestText, type VsCodeSetting, VsCodeSettingTable } from 'greybel-project';

import type { Manifest } from './manifest.js';

/** The value of a setting: what `greybel.json` writes, as JSON. */
type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type JsonObject = { [key: string]: Json };

/** Maps `greybel.json` to greybel-lsp settings, as greybel-vs does. */
export class LanguageServerSettings {
  readonly #settings: readonly VsCodeSetting[];

  constructor(table: VsCodeSettingTable) {
    this.#settings = table.getSettings();
  }

  createSettings(manifest: Manifest): JsonObject {
    const values = JSON.parse(ManifestText.write(manifest)) as JsonObject;
    const settings: JsonObject = {};

    for (const { path, key, format } of this.#settings) {
      const value = this.#getValueAt(values, path);

      if (value === undefined) continue;
      this.#setAt(settings, key.split('.'), this.#formatValue(value, format));
    }

    return settings;
  }

  #formatValue(value: Json, format: ListFormat | undefined): Json {
    const items = Array.isArray(value) ? value.map(String) : [];

    switch (format) {
      case ListFormat.CommaList:
        return items.join(',');
      case ListFormat.SpaceList:
        return items.join(' ');
      case ListFormat.First:
        return items[0] ?? null;
      default:
        return value;
    }
  }

  #getValueAt(object: JsonObject, path: readonly string[]): Json | undefined {
    let current: Json | undefined = object;

    for (const name of path) current = LanguageServerSettings.#isObject(current) ? current[name] : undefined;

    return current;
  }

  #setAt(object: JsonObject, path: readonly string[], value: Json): void {
    let current = object;

    for (const name of path.slice(0, -1)) {
      const next = current[name];

      current = LanguageServerSettings.#isObject(next) ? next : (current[name] = {});
    }

    current[path[path.length - 1]!] = value;
  }

  static #isObject(value: Json | undefined): value is JsonObject {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
  }
}

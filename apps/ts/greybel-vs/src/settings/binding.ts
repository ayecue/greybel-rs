import { ListFormat, type VsCodeSetting, VsCodeSettingTable } from 'greybel-project';
import type { WorkspaceConfiguration } from 'vscode';

/** The text of `greybel.json` and of settings, edited as JSON so that values a sync does not mirror stay as written. */
export type Json = null | boolean | number | string | Json[] | JsonObject;
export type JsonObject = { [key: string]: Json };

export class JsonPath {
  readonly #parts: readonly string[];

  constructor(parts: readonly string[]) {
    this.#parts = parts;
  }

  static isObject(value: Json | undefined): value is JsonObject {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
  }

  read(object: JsonObject): Json | undefined {
    let current: Json | undefined = object;

    for (const name of this.#parts) current = JsonPath.isObject(current) ? current[name] : undefined;

    return current;
  }

  write(object: JsonObject, value: Json): void {
    let current = object;

    for (const name of this.#parts.slice(0, -1)) {
      const next = current[name];

      current = JsonPath.isObject(next) ? next : (current[name] = {});
    }

    current[this.#parts[this.#parts.length - 1]!] = value;
  }

  /** Deletes the value and any objects left empty, returning whether a value existed. */
  delete(object: JsonObject): boolean {
    return this.#deleteParts(object, this.#parts);
  }

  #deleteParts(object: JsonObject, parts: readonly string[]): boolean {
    const [name, ...tail] = parts;
    const next = object[name!];

    if (tail.length === 0) return delete object[name!];
    if (!JsonPath.isObject(next) || !this.#deleteParts(next, tail)) return false;
    if (Object.keys(next).length === 0) delete object[name!];

    return true;
  }
}

/** A path of a value in the JSON of a schema's root struct, such as `greybel.json`, and the extension setting that mirrors it. */
export class SettingBinding {
  /** Setting key under the `greybel` configuration section. */
  readonly key: string;
  readonly #path: JsonPath;
  readonly #format?: ListFormat;
  readonly #hasTextValues: boolean;

  constructor(setting: VsCodeSetting) {
    this.key = setting.key;
    this.#path = new JsonPath(setting.path);
    this.#format = setting.format;
    this.#hasTextValues = setting.type.kind === 'record' && setting.type.value.kind === 'string';
  }

  read(manifest: JsonObject): Json | undefined {
    return this.#path.read(manifest);
  }

  write(manifest: JsonObject, value: Json): void {
    this.#path.write(manifest, value);
  }

  delete(manifest: JsonObject): boolean {
    return this.#path.delete(manifest);
  }

  /** Converts a `greybel.json` value to its extension-setting representation. */
  toSetting(value: Json): Json {
    const items = Array.isArray(value) ? value.map(String) : [];

    switch (this.#format) {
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

  /** Converts a setting value to its `greybel.json` representation; values of a record of strings become text. */
  toManifestValue(value: Json): Json {
    const text = typeof value === 'string' ? value : '';

    switch (this.#format) {
      case ListFormat.CommaList:
        return text
          .split(',')
          .map((item) => item.trim())
          .filter((item) => item !== '');
      case ListFormat.SpaceList:
        return text.split(' ').filter((item) => item !== '');
      case ListFormat.First:
        return text === '' ? [] : [text];
      default:
        return this.#hasTextValues && JsonPath.isObject(value)
          ? Object.fromEntries(
              Object.entries(value).map(([name, item]) => [
                name,
                typeof item === 'string' ? item : JSON.stringify(item)
              ])
            )
          : value;
    }
  }
}

/** The bindings of the settings a schema's `vscode_*` tags name. */
export class BindingTable {
  readonly #bindings: readonly SettingBinding[];

  constructor(table: VsCodeSettingTable) {
    this.#bindings = table.getSettings().map((setting) => new SettingBinding(setting));
  }

  get values(): readonly SettingBinding[] {
    return this.#bindings;
  }

  /** The JSON of the root struct with the values of `configuration`, the `greybel` section; a `null` setting is unset. */
  readJson(configuration: WorkspaceConfiguration): JsonObject {
    const json: JsonObject = {};

    for (const binding of this.#bindings) {
      const value = configuration.get<Json>(binding.key);

      if (value === undefined || value === null) continue;
      binding.write(json, binding.toManifestValue(value));
    }

    return json;
  }
}

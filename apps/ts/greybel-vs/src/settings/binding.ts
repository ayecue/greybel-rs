import { ListFormat, type VsCodeSetting, VsCodeSettingTable } from 'greybel-project';
import type { WorkspaceConfiguration } from 'vscode';

/** Edited as raw JSON, so values a sync does not mirror are preserved. */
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
    let currentValue: Json | undefined = object;

    for (const name of this.#parts) currentValue = JsonPath.isObject(currentValue) ? currentValue[name] : undefined;

    return currentValue;
  }

  write(object: JsonObject, value: Json): void {
    let currentObject = object;

    for (const name of this.#parts.slice(0, -1)) {
      const nextValue = currentObject[name];

      currentObject = JsonPath.isObject(nextValue) ? nextValue : (currentObject[name] = {});
    }

    currentObject[this.#parts[this.#parts.length - 1]!] = value;
  }

  delete(object: JsonObject): boolean {
    return this.#deleteParts(object, this.#parts);
  }

  #deleteParts(object: JsonObject, parts: readonly string[]): boolean {
    const [name, ...tail] = parts;
    const nextValue = object[name!];

    if (tail.length === 0) return delete object[name!];
    if (!JsonPath.isObject(nextValue) || !this.#deleteParts(nextValue, tail)) return false;
    if (Object.keys(nextValue).length === 0) delete object[name!];

    return true;
  }
}

export class SettingBinding {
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

  convertToSetting(value: Json): Json {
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

  convertToManifestValue(value: Json): Json {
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

export class BindingTable {
  readonly #bindings: readonly SettingBinding[];

  constructor(table: VsCodeSettingTable) {
    this.#bindings = table.getSettings().map((setting) => new SettingBinding(setting));
  }

  get values(): readonly SettingBinding[] {
    return this.#bindings;
  }

  readJson(configuration: WorkspaceConfiguration): JsonObject {
    const json: JsonObject = {};

    for (const binding of this.#bindings) {
      const value = configuration.get<Json>(binding.key);

      if (value === undefined || value === null) continue;
      binding.write(json, binding.convertToManifestValue(value));
    }

    return json;
  }
}

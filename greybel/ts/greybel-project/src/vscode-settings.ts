import { Tag, type FieldTagContainer, type StructMetadata, type ValueType } from 'typedef-core';

import { ListFormat, Manifest } from './manifest.generated.js';

const SETTING_TAG = 'vscode_setting';
const SECTION_TAG = 'vscode_section';
const FORMAT_TAG = 'vscode_format';

/** A greybel-vs setting and the `greybel.json` value it mirrors, from the `vscode_*` tags of schemas/greybel. */
export interface VsCodeSetting {
  /** The key below the `greybel` section. */
  readonly key: string;
  /** The JSON keys of the value in `greybel.json`. */
  readonly path: readonly string[];
  /** How the setting writes a list; absent when it writes the value as `greybel.json` does. */
  readonly format?: ListFormat;
}

/** The greybel-vs settings that mirror `greybel.json` values, read from `Manifest`'s field metadata. */
export class VsCodeSettingTable {
  static readonly SECTION = 'greybel';

  readonly #settings: readonly VsCodeSetting[];

  constructor() {
    this.#settings = this.#collect(Manifest, [], undefined);
  }

  getSettings(): readonly VsCodeSetting[] {
    return this.#settings;
  }

  #collect(type: StructMetadata, path: readonly string[], section: string | undefined): VsCodeSetting[] {
    return type.fields.flatMap((field): VsCodeSetting[] => {
      const fieldPath = [...path, field.property];
      const setting = this.#findText(field, SETTING_TAG);

      if (setting !== undefined) {
        const key = section === undefined ? setting : `${section}.${setting}`;
        const format = Tag.find(field.tags, FORMAT_TAG)?.value as ListFormat | undefined;

        return [{ key: this.#removeSection(key), path: fieldPath, format }];
      }

      const inner = this.#findStruct(field.type);

      return inner === undefined ? [] : this.#collect(inner, fieldPath, this.#findText(field, SECTION_TAG) ?? section);
    });
  }

  #removeSection(key: string): string {
    const prefix = `${VsCodeSettingTable.SECTION}.`;

    return key.startsWith(prefix) ? key.slice(prefix.length) : key;
  }

  #findText(field: FieldTagContainer, tag: string): string | undefined {
    const value = Tag.find(field.tags, tag)?.value;

    return typeof value === 'string' ? value : undefined;
  }

  #findStruct(type: ValueType): StructMetadata | undefined {
    if (type.kind === 'nullable') return this.#findStruct(type.value);

    return type.kind === 'struct' ? type.of() : undefined;
  }
}

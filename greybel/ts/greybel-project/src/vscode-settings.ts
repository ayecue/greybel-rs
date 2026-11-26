import { Tag, type FieldTagContainer, type StructMetadata, type ValueType } from 'typedef-core';

import { ListFormat, Manifest } from './manifest.generated.js';

const SETTING_TAG = 'vscode_setting';
const SECTION_TAG = 'vscode_section';
const FORMAT_TAG = 'vscode_format';

/** A greybel-vs setting and the value it mirrors, from the `vscode_*` tags of a schema such as schemas/greybel. */
export interface VsCodeSetting {
  /** The key below the `greybel` section. */
  readonly key: string;
  /** The JSON keys of the value below the root struct, such as `greybel.json`'s. */
  readonly path: readonly string[];
  /** How the setting writes a list; absent when it writes the value as the JSON does. */
  readonly format?: ListFormat;
  /** The type of the value in the JSON. */
  readonly type: ValueType;
}

/**
 * The greybel-vs settings the `vscode_*` tags of a struct's fields name, read from its field metadata: by default
 * `Manifest`'s, which mirror `greybel.json` values.
 */
export class VsCodeSettingTable {
  static readonly SECTION = 'greybel';

  readonly #settings: readonly VsCodeSetting[];

  constructor(root: StructMetadata = Manifest) {
    this.#settings = this.#collect(root, [], undefined);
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

        return [{ key: this.#removeSection(key), path: fieldPath, format, type: field.type }];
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

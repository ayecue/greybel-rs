import type { ValueType } from './metadata.js';
import { Tag } from './tag.js';

/** The metadata of a field of a generated struct class: its names, value type, doc comment and tags. */
export class FieldTagContainer {
  constructor(
    readonly name: string,
    readonly property: string,
    readonly type: ValueType,
    readonly tags: readonly Tag[],
    readonly docs?: string
  ) {}

  /** The first of `fields` with the tag `tag`. */
  static findByTag(fields: readonly FieldTagContainer[], tag: string): FieldTagContainer | undefined {
    return fields.find((field) => Tag.find(field.tags, tag) !== undefined);
  }
}

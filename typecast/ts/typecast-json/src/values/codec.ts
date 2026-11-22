import type { MemberTagContainer } from 'typedef-core';

import type { JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';

/** How one type's values are written as and read from JSON. */
export interface JsonValueCodec<T> {
  write(writer: JsonWriter, value: T): void;
  read(reader: JsonReader): T;
}

/** A generated class: instances write themselves, and the class reads an instance. */
export interface JsonClass<T> {
  readJson(reader: JsonReader): T;
}

/** The namespace of a generated enumeration: its members, and the minor that added each member added after the first. */
export interface JsonEnumerationNamespace {
  readonly members: readonly MemberTagContainer[];
  readonly jsonAdditions?: ReadonlyMap<number, number>;
  readonly jsonTexts?: ReadonlyMap<number, string>;
}

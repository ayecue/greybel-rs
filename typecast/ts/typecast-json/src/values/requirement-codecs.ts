import { Requirement, type Pattern } from 'typedef-core';

import type { JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';
import type { JsonValueCodec } from './codec.js';

const UTF8 = new TextEncoder();

/** A value with a length: a string in UTF-8 bytes, bytes, an array, a map or the entries of a record. */
export type Measurable =
  string | Uint8Array | readonly unknown[] | ReadonlyMap<unknown, unknown> | Record<string, unknown>;

/** `codec` with the values it reads checked against `min..=max` when the reader validates. */
export class JsonRangeCheck<T extends number | bigint> implements JsonValueCodec<T> {
  constructor(
    readonly codec: JsonValueCodec<T>,
    readonly min: T | number,
    readonly max: T | number
  ) {}

  write(writer: JsonWriter, value: T): void {
    this.codec.write(writer, value);
  }

  read(reader: JsonReader): T {
    const value = this.codec.read(reader);

    if (!reader.validates) return value;

    if (value < this.min) throw reader.failValidation(Requirement.Minimum, this.min);

    if (value > this.max) throw reader.failValidation(Requirement.Maximum, this.max);

    return value;
  }
}

/** `codec` with the length of the values it reads checked against `min..=max`, and strings against `pattern`. */
export class JsonLengthCheck<T extends Measurable> implements JsonValueCodec<T> {
  constructor(
    readonly codec: JsonValueCodec<T>,
    readonly min: number,
    readonly max: number,
    readonly pattern?: Pattern
  ) {}

  static measure(value: Measurable): number {
    if (typeof value === 'string') return UTF8.encode(value).length;

    if (value instanceof Uint8Array || Array.isArray(value)) return value.length;

    if (value instanceof Map) return value.size;

    return Object.keys(value).length;
  }

  write(writer: JsonWriter, value: T): void {
    this.codec.write(writer, value);
  }

  read(reader: JsonReader): T {
    const value = this.codec.read(reader);

    if (!reader.validates) return value;

    const length = JsonLengthCheck.measure(value);

    if (length < this.min) throw reader.failValidation(Requirement.MinLength, this.min);

    if (length > this.max) throw reader.failValidation(Requirement.MaxLength, this.max);

    if (this.pattern !== undefined && typeof value === 'string') {
      const bytes = UTF8.encode(value);

      if (!this.pattern.matches(bytes, 0, bytes.length)) throw reader.failValidation(Requirement.Pattern);
    }

    return value;
  }
}

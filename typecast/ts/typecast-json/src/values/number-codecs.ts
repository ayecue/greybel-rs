import { JsonEncodeError, JsonEncodeFailure } from '../errors.js';
import type { JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';
import type { JsonValueCodec } from './codec.js';

const INTEGER = /^-?(0|[1-9][0-9]*)$/;

/** An integer of at most 32 bits, written as a number in `min..=max`. */
export class JsonIntegerCodec implements JsonValueCodec<number> {
  constructor(
    readonly min: number,
    readonly max: number
  ) {}

  /** @throws {JsonEncodeError} for a value that isn't an integer in `min..=max`. */
  write(writer: JsonWriter, value: number): void {
    if (!Number.isInteger(value) || value < this.min || value > this.max)
      throw new JsonEncodeError(JsonEncodeFailure.OutOfRange);

    writer.writeNumber(value);
  }

  read(reader: JsonReader): number {
    const value = reader.readNumber();

    if (!Number.isInteger(value)) throw reader.fail('expected an integer, not a fraction');

    if (value < this.min || value > this.max) throw reader.fail('the number is out of range');

    return value;
  }
}

/** A 64-bit integer, written as a string: JSON numbers lose their precision above 2^53 in most readers. */
export class JsonWideIntegerCodec implements JsonValueCodec<bigint> {
  constructor(
    readonly min: bigint,
    readonly max: bigint
  ) {}

  /** @throws {JsonEncodeError} for a value outside `min..=max`. */
  write(writer: JsonWriter, value: bigint): void {
    if (value < this.min || value > this.max) throw new JsonEncodeError(JsonEncodeFailure.OutOfRange);

    writer.writeString(value.toString());
  }

  read(reader: JsonReader): bigint {
    const text = reader.readString();

    if (!INTEGER.test(text)) throw reader.fail('expected an integer, not a fraction');

    const value = BigInt(text);

    if (value < this.min || value > this.max) throw reader.fail('the number is out of range');

    return value;
  }
}

/** A finite float of 32 or 64 bits. */
export class JsonFloatCodec implements JsonValueCodec<number> {
  constructor(readonly bits: 32 | 64) {}

  write(writer: JsonWriter, value: number): void {
    if (this.bits === 32) writer.writeF32(value);
    else writer.writeNumber(value);
  }

  read(reader: JsonReader): number {
    const number = reader.readNumber();
    const value = this.bits === 32 ? Math.fround(number) : number;

    if (!Number.isFinite(value)) throw reader.fail('the number is out of range');

    return value;
  }
}

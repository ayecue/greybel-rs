import { JsonEncodeError, JsonEncodeFailure } from '../errors.js';
import type { JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';
import type { JsonValueCodec } from './codec.js';
import type { JsonStruct } from './structs.js';

/** The reader of each variant of a union by its text. */
export type JsonVariantTable<T> = Readonly<Record<string, (payload: JsonReader) => T>>;

/**
 * The object of a generated union `name`: one entry, named after the variant, whose value is the variant's value, an
 * object of its fields or an empty object.
 */
export class JsonUnion<T> {
  readonly name: string;
  readonly #getVariants: () => JsonVariantTable<T>;
  #variants: JsonVariantTable<T> | undefined;

  /** `getVariants` returns the readers of the variants once the module declares them. */
  constructor(name: string, getVariants: () => JsonVariantTable<T>) {
    this.name = name;
    this.#getVariants = getVariants;
  }

  writeValue<V>(writer: JsonWriter, variant: string, codec: JsonValueCodec<V>, value: V, since = 0): void {
    this.#beginVariant(writer, variant, since);
    codec.write(writer, value);
    writer.endObject();
  }

  writeFields(writer: JsonWriter, variant: string, struct: JsonStruct<unknown>, body: object, since = 0): void {
    this.#beginVariant(writer, variant, since);
    struct.write(writer, body);
    writer.endObject();
  }

  writeUnit(writer: JsonWriter, variant: string, since = 0): void {
    this.#beginVariant(writer, variant, since);
    writer.beginObject();
    writer.endObject();
    writer.endObject();
  }

  read(reader: JsonReader): T {
    const object = reader.readObject();
    const entries = object.getEntries();

    if (entries.length !== 1)
      throw object.fail('a union value is an object with exactly one entry, named after its variant');

    const [key, payload] = entries[0]!;
    const variant = key.readString();
    const variants = this.#getVariantTable();
    const read = Object.hasOwn(variants, variant) ? variants[variant] : undefined;

    if (read === undefined) throw payload.fail(`\`${variant}\` isn't a variant of \`${this.name}\``);

    return read(payload);
  }

  /** Reads the object of the unit variant `variant`, whose entries fail when the reader rejects unknown fields. */
  readUnit(payload: JsonReader, variant: string): void {
    const [entry] = payload.readObject().getEntries();

    if (entry === undefined || !payload.rejectsUnknownFields) return;

    const [key] = entry;

    throw key.fail(`\`${key.readString()}\` isn't a field of \`${this.name}.${variant}\``);
  }

  #getVariantTable(): JsonVariantTable<T> {
    this.#variants ??= this.#getVariants();

    return this.#variants;
  }

  #beginVariant(writer: JsonWriter, variant: string, since: number): void {
    if (writer.minor < since) throw new JsonEncodeError(JsonEncodeFailure.Unavailable);

    writer.beginObject();
    writer.writeKey(variant);
  }
}

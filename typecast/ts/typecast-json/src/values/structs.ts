import type { JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';
import type { JsonValueCodec } from './codec.js';

/** A field of a struct or union variant: its property, its key, and how its value is written and read. */
export interface JsonField {
  readonly property: string;
  /** The key of the field's entry when it isn't `property`, such as `$schema`. */
  readonly key?: string;
  readonly codec: JsonValueCodec<unknown>;
  /** Whether a read fails when the object has no entry for the field: it is neither optional nor defaulted. */
  readonly required?: boolean;
  /** The minor that added the field; writers of older minors omit it. */
  readonly since?: number;
}

/**
 * A `flatten` field, whose struct's fields are entries of the containing object and, as the generated class declares
 * them, properties of the containing body.
 */
export interface JsonFlattenField {
  readonly property: string;
  readonly flatten: () => JsonStructType<object>;
  readonly since?: number;
}

export type JsonFieldEntry = JsonField | JsonFlattenField;

/** A generated struct class, created from the body its fields make. */
export interface JsonStructType<T> {
  readonly jsonFields: readonly JsonFieldEntry[];
  readonly jsonStruct: JsonStruct<T>;
  new (body: never): T;
}

/**
 * The object of a generated struct `name`: the entries of its fields, written from and read into the body of the
 * struct in one pass over the object's entries.
 */
export class JsonStruct<T> {
  readonly name: string;
  readonly #type: JsonStructType<T>;
  #fieldTable: Map<string, JsonField> | undefined;

  constructor(type: JsonStructType<T>, name: string) {
    this.#type = type;
    this.name = name;
  }

  /** Writes `body`, the object of the struct's fields, as an object of their entries. */
  write(writer: JsonWriter, body: object): void {
    writer.beginObject();
    this.writeFields(writer, body);
    writer.endObject();
  }

  /** Writes the entries of the fields of `body` into the object the writer is in. */
  writeFields(writer: JsonWriter, body: object): void {
    for (const field of this.#type.jsonFields) {
      if ((field.since ?? 0) > writer.minor) continue;

      const value = (body as Readonly<Record<string, unknown>>)[field.property];

      if ('flatten' in field) {
        field.flatten().jsonStruct.writeFields(writer, body);
      } else if (value !== undefined) {
        writer.writeKey(field.key ?? field.property);
        field.codec.write(writer, value);
      }
    }
  }

  read(reader: JsonReader): T {
    const object = reader.readObject();
    const fields = this.#getFieldTable();
    const body: Record<string, unknown> = {};

    for (const [key, value] of object.getEntries()) {
      const text = key.readString();
      const field = fields.get(text);

      if (field === undefined) {
        if (reader.rejectsUnknownFields) throw key.fail(`\`${text}\` isn't a field of \`${this.name}\``);

        continue;
      }

      body[field.property] = field.codec.read(value);
    }

    for (const field of fields.values()) {
      if (field.required === true && !(field.property in body))
        throw object.fail(`the field \`${field.key ?? field.property}\` is missing`);
    }

    return new this.#type(body as never);
  }

  /** The field of each key, with those of the structs of `flatten` fields. */
  #getFieldTable(): Map<string, JsonField> {
    if (this.#fieldTable !== undefined) return this.#fieldTable;

    const table = new Map<string, JsonField>();

    for (const field of this.#type.jsonFields) {
      if ('flatten' in field) {
        for (const [key, entry] of field.flatten().jsonStruct.#getFieldTable()) table.set(key, entry);
      } else {
        table.set(field.key ?? field.property, field);
      }
    }

    this.#fieldTable = table;

    return table;
  }
}

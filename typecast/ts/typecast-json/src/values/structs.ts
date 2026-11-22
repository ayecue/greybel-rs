import { BODY } from 'typedef-core';

import type { JsonObject, JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';
import type { JsonValueCodec } from './codec.js';

/** A field of a struct or union variant: its property, also its key, and how its value is written and read. */
export interface JsonField {
  readonly property: string;
  readonly codec: JsonValueCodec<unknown>;
  /** Whether a read fails when the object has no entry for the field: it is neither optional nor defaulted. */
  readonly required?: boolean;
  /** The minor that added the field; writers of older minors omit it. */
  readonly since?: number;
}

/** A `flatten` field, whose struct's fields are entries of the containing object. */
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

/** A field of a struct and the struct it belongs to: the struct itself, or the struct of a `flatten` field. */
interface JsonFieldOwner {
  readonly field: JsonField;
  readonly owner: JsonStruct<unknown>;
}

/**
 * The object of a generated struct `name`: the entries of its fields, written from and read into the body of the
 * struct in one pass over the object's entries.
 */
export class JsonStruct<T> {
  readonly name: string;
  readonly #type: JsonStructType<T>;
  #fieldTable: Map<string, JsonFieldOwner> | undefined;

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
        field.flatten().jsonStruct.writeFields(writer, (value as { [BODY]: object })[BODY]);
      } else if (value !== undefined) {
        writer.writeKey(field.property);
        field.codec.write(writer, value);
      }
    }
  }

  read(reader: JsonReader): T {
    const object = reader.readObject();
    const fields = this.#getFieldTable();
    const bodies = new Map<JsonStruct<unknown>, Record<string, unknown>>();

    for (const [key, value] of object.getEntries()) {
      const text = key.readString();
      const entry = fields.get(text);

      if (entry === undefined) {
        if (reader.rejectsUnknownFields) throw key.fail(`\`${text}\` isn't a field of \`${this.name}\``);

        continue;
      }

      let body = bodies.get(entry.owner);

      if (body === undefined) {
        body = {};
        bodies.set(entry.owner, body);
      }

      body[entry.field.property] = entry.field.codec.read(value);
    }

    return this.#createStruct(object, bodies);
  }

  /** The field of each key, with those of the structs of `flatten` fields, and the struct it belongs to. */
  #getFieldTable(): Map<string, JsonFieldOwner> {
    if (this.#fieldTable !== undefined) return this.#fieldTable;

    const table = new Map<string, JsonFieldOwner>();

    for (const field of this.#type.jsonFields) {
      if ('flatten' in field) {
        for (const [key, entry] of field.flatten().jsonStruct.#getFieldTable()) table.set(key, entry);
      } else {
        table.set(field.property, { field, owner: this });
      }
    }

    this.#fieldTable = table;

    return table;
  }

  /** The struct of the fields `bodies` read, with the defaults of absent fields and its `flatten` structs. */
  #createStruct(object: JsonObject, bodies: ReadonlyMap<JsonStruct<unknown>, Record<string, unknown>>): T {
    const body = bodies.get(this) ?? {};

    for (const field of this.#type.jsonFields) {
      if ('flatten' in field) body[field.property] = field.flatten().jsonStruct.#createStruct(object, bodies);
      else if (field.required === true && !(field.property in body))
        throw object.fail(`the field \`${field.property}\` is missing`);
    }

    return new this.#type(body as never);
  }
}

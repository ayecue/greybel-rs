import { Requirement, ValidationError } from 'typedef-core';

import { JsonDecodeError, JsonLocation, JsonValidationError } from '../errors.js';
import { JsonDocument } from './document.js';
import { JsonPath } from './path.js';

const UTF8 = new TextDecoder('utf-8', { fatal: true });
const NEWEST_MINOR = 0xffff;
const SURROGATE = /\p{Surrogate}/u;

export interface JsonReaderOptions {
  readonly minor?: number;
  readonly validates?: boolean;
  /**
   * Fails for an object entry that isn't a field of its struct or variant, such as a misspelled one, instead of
   * skipping it as a field of a newer minor.
   */
  readonly rejectsUnknownFields?: boolean;
}

/**
 * Reads typedef values from a JSON document, or from one value of it for a field, item or entry. The document is read
 * with `JSON.parse`, so an object entry whose key appears again is replaced by the later one; the positions of errors
 * are found only when a read fails.
 */
export class JsonReader {
  readonly minor: number;
  readonly validates: boolean;
  readonly rejectsUnknownFields: boolean;
  readonly #document: JsonDocument;
  readonly #value: unknown;
  readonly #path: JsonPath;
  readonly #key: boolean;

  private constructor(
    document: JsonDocument,
    value: unknown,
    path: JsonPath,
    key: boolean,
    options: Required<JsonReaderOptions>
  ) {
    this.#document = document;
    this.#value = value;
    this.#path = path;
    this.#key = key;
    this.minor = options.minor;
    this.validates = options.validates;
    this.rejectsUnknownFields = options.rejectsUnknownFields;
  }

  /** A reader of the document `input`; a document that isn't JSON fails the first read. */
  static parse(input: Uint8Array | string, options: JsonReaderOptions = {}): JsonReader {
    const document = JsonReader.#readDocument(input);

    return new JsonReader(document, document.value, JsonPath.DOCUMENT, false, {
      minor: options.minor ?? NEWEST_MINOR,
      validates: options.validates ?? false,
      rejectsUnknownFields: options.rejectsUnknownFields ?? false
    });
  }

  isNull(): boolean {
    return this.#getValue() === null;
  }

  readNull(): null {
    if (this.#getValue() !== null) throw this.#failType('null');

    return null;
  }

  readBool(): boolean {
    const value = this.#getValue();

    if (typeof value !== 'boolean') throw this.#failType('a boolean');

    return value;
  }

  readString(): string {
    const value = this.#getValue();

    if (typeof value !== 'string') throw this.#failType('a string');

    if (SURROGATE.test(value)) throw this.#document.createStringError();

    return value;
  }

  readNumber(): number {
    const value = this.#getValue();

    if (typeof value !== 'number') throw this.#failType('a number');

    return value;
  }

  /** The reader of each item of an array. */
  readArray(): JsonReader[] {
    const value = this.#getValue();

    if (!Array.isArray(value)) throw this.#failType('an array');

    return value.map((item: unknown, index) => this.#createChild(item, index, false));
  }

  readObject(): JsonObject {
    const value = this.#getValue();

    if (!JsonReader.#isObject(value)) throw this.#failType('an object');

    return new JsonObject(
      this,
      Object.keys(value).map((key) => [this.#createChild(key, key, true), this.#createChild(value[key], key, false)])
    );
  }

  fail(failure: string): JsonDecodeError {
    return new JsonDecodeError(failure, this.getLocation());
  }

  /** The error of this value for a requirement it doesn't meet, with the bound the requirement names. */
  failValidation(requirement: Requirement, bound?: number | bigint): JsonValidationError {
    return new JsonValidationError(
      new ValidationError(requirement),
      this.getLocation(),
      bound === undefined
        ? ValidationError.describeRequirement(requirement)
        : ValidationError.describeBound(requirement, bound)
    );
  }

  getLocation(): JsonLocation {
    return this.#document.locate(this.#path, this.#key);
  }

  #createChild(value: unknown, segment: string | number, key: boolean): JsonReader {
    return new JsonReader(this.#document, value, new JsonPath(this.#path, segment), key, this);
  }

  #getValue(): unknown {
    const error = this.#document.syntaxError;

    if (error !== undefined) throw error;

    return this.#value;
  }

  #failType(target: string): JsonDecodeError {
    return this.fail(`expected ${target}, not ${JsonReader.#describeKind(this.#value)}`);
  }

  static #describeKind(value: unknown): string {
    if (value === null) return 'null';

    if (Array.isArray(value)) return 'an array';

    switch (typeof value) {
      case 'boolean':
        return 'a boolean';
      case 'number':
        return 'a number';
      case 'string':
        return 'a string';
      default:
        return 'an object';
    }
  }

  static #isObject(value: unknown): value is Readonly<Record<string, unknown>> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
  }

  static #readDocument(input: Uint8Array | string): JsonDocument {
    if (typeof input === 'string') return JsonDocument.parse(input);

    let text: string;

    try {
      text = UTF8.decode(input);
    } catch {
      return JsonDocument.fromError(new JsonDecodeError("the input isn't UTF-8", JsonLocation.DOCUMENT_START));
    }

    return JsonDocument.parse(text);
  }
}

/** The entries of an object, read by key. */
export class JsonObject {
  readonly #reader: JsonReader;
  readonly #entries: readonly (readonly [JsonReader, JsonReader])[];

  constructor(reader: JsonReader, entries: readonly (readonly [JsonReader, JsonReader])[]) {
    this.#reader = reader;
    this.#entries = entries;
  }

  get size(): number {
    return this.#entries.length;
  }

  /** The readers of the key, a string, and of the value of each entry, in the order of `Object.keys`: keys that are integers first. */
  getEntries(): readonly (readonly [JsonReader, JsonReader])[] {
    return this.#entries;
  }

  fail(failure: string): JsonDecodeError {
    return this.#reader.fail(failure);
  }
}

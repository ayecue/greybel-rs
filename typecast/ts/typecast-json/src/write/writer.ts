import { JsonEncodeError, JsonEncodeFailure } from '../errors.js';

const UTF8 = new TextEncoder();
const NEWEST_MINOR = 0xffff;

/** Writes compact JSON: no whitespace, and newlines only escaped. */
export class JsonWriter {
  minor = NEWEST_MINOR;
  #text = '';
  /** For each open array or object, whether its next element needs a comma before it. */
  readonly #commas: boolean[] = [];
  #hasKey = false;

  beginObject(): void {
    this.#beginValue();
    this.#text += '{';
    this.#commas.push(false);
  }

  endObject(): void {
    this.#commas.pop();
    this.#text += '}';
  }

  beginArray(): void {
    this.#beginValue();
    this.#text += '[';
    this.#commas.push(false);
  }

  endArray(): void {
    this.#commas.pop();
    this.#text += ']';
  }

  /** Writes the key of the next entry of the open object. */
  writeKey(key: string): void {
    this.#beginValue();
    this.#text += `${JSON.stringify(key)}:`;
    this.#hasKey = true;
  }

  writeNull(): void {
    this.#writeToken('null');
  }

  writeBool(value: boolean): void {
    this.#writeToken(value ? 'true' : 'false');
  }

  writeString(value: string): void {
    this.#writeToken(JSON.stringify(value));
  }

  /** @throws {JsonEncodeError} for NaN or an infinity. */
  writeNumber(value: number): void {
    if (!Number.isFinite(value)) throw new JsonEncodeError(JsonEncodeFailure.NonFinite);
    this.#writeToken(JsonWriter.#formatNumber(value));
  }

  /** `value` as JavaScript writes it, with the sign of `-0` as the Rust and C# writers have it. */
  static #formatNumber(value: number): string {
    return Object.is(value, -0) ? '-0' : String(value);
  }

  /** Writes the shortest number text that reads back as the 32-bit float `value`. */
  writeF32(value: number): void {
    if (!Number.isFinite(value)) throw new JsonEncodeError(JsonEncodeFailure.NonFinite);

    if (Object.is(value, -0)) return this.#writeToken('-0');

    for (let precision = 1; precision <= 9; precision++) {
      const text = String(Number(value.toPrecision(precision)));

      if (Math.fround(Number(text)) === value) return this.#writeToken(text);
    }

    this.#writeToken(String(value));
  }

  getText(): string {
    return this.#text;
  }

  toBytes(): Uint8Array {
    return UTF8.encode(this.#text);
  }

  clear(): void {
    this.#text = '';
    this.#commas.length = 0;
    this.#hasKey = false;
  }

  #writeToken(token: string): void {
    this.#beginValue();
    this.#text += token;
  }

  #beginValue(): void {
    if (this.#hasKey) {
      this.#hasKey = false;

      return;
    }

    const last = this.#commas.length - 1;

    if (last < 0) return;
    if (this.#commas[last]) this.#text += ',';
    this.#commas[last] = true;
  }
}

import { JsonDecodeError, JsonLocation } from '../errors.js';
import { JsonKind, type JsonNode } from './node.js';
import { JsonParser } from './parser.js';
import type { JsonPath } from './path.js';

/**
 * A JSON document read with `JSON.parse`. The positions of its values come from the positional `JsonParser`, which
 * only runs for an error: it reports a document that isn't JSON, and finds the line and column of a failing value.
 */
export class JsonDocument {
  readonly text: string;
  readonly value: unknown;
  readonly syntaxError: JsonDecodeError | undefined;
  #nodes: JsonNode | undefined;

  private constructor(text: string, value: unknown, syntaxError: JsonDecodeError | undefined) {
    this.text = text;
    this.value = value;
    this.syntaxError = syntaxError;
  }

  static parse(text: string): JsonDocument {
    try {
      return new JsonDocument(text, JSON.parse(text), undefined);
    } catch {
      const document = new JsonDocument(text, undefined, undefined);

      return new JsonDocument(
        text,
        undefined,
        document.#findSyntaxError() ?? new JsonDecodeError('expected a value', JsonLocation.DOCUMENT_START)
      );
    }
  }

  static fromError(error: JsonDecodeError): JsonDocument {
    return new JsonDocument('', undefined, error);
  }

  /** The syntax error of a string the document contains that `JSON.parse` accepts but isn't text: an unpaired surrogate. */
  createStringError(): JsonDecodeError {
    return this.#findSyntaxError() ?? new JsonDecodeError('an unpaired surrogate', JsonLocation.DOCUMENT_START);
  }

  /** The location of the value at `path`, or of its key when `key` is set. */
  locate(path: JsonPath, key: boolean): JsonLocation {
    let node = this.#getNodes();
    const segments = path.getSegments();

    for (const [index, segment] of segments.entries()) {
      if (typeof segment === 'number') {
        if (node.kind !== JsonKind.Array) break;

        node = node.items[segment] ?? node;

        continue;
      }

      if (node.kind !== JsonKind.Object) break;

      const entry = [...node.entries].reverse().find((candidate) => candidate.key.value === segment);

      if (entry === undefined) break;

      node = key && index === segments.length - 1 ? entry.key : entry.value;
    }

    return new JsonLocation(path.describe(), node.line, node.column);
  }

  #getNodes(): JsonNode {
    this.#nodes ??= JsonParser.parse(this.text);

    return this.#nodes;
  }

  #findSyntaxError(): JsonDecodeError | undefined {
    try {
      this.#nodes = JsonParser.parse(this.text);

      return undefined;
    } catch (error) {
      if (error instanceof JsonDecodeError) return error;

      throw error;
    }
  }
}

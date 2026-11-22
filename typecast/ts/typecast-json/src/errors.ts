import { ValidationError } from 'typedef-core';

/** Where a value is: its path from the document's value, such as `programs[1].name`, and its line and column, both starting at 1. */
export class JsonLocation {
  static readonly DOCUMENT_START = new JsonLocation('', 1, 1);

  constructor(
    readonly path: string,
    readonly line: number,
    readonly column: number
  ) {}

  describe(): string {
    const position = `line ${this.line}, column ${this.column}`;

    return this.path === '' ? position : `\`${this.path}\` at ${position}`;
  }
}

export enum JsonEncodeFailure {
  NonFinite,
  /** The value's variant or member is newer than the minor version written. */
  Unavailable,
  /** A number or text that isn't a value of its type, which the type system of TypeScript doesn't rule out. */
  OutOfRange
}

const ENCODE_FAILURE_MESSAGES: Readonly<Record<JsonEncodeFailure, string>> = {
  [JsonEncodeFailure.NonFinite]: "a number is NaN or infinite, which JSON can't represent",
  [JsonEncodeFailure.Unavailable]: "the version written doesn't declare the value",
  [JsonEncodeFailure.OutOfRange]: 'a value is outside the values of its type'
};

export class JsonEncodeError extends Error {
  override readonly name = 'JsonEncodeError';

  constructor(readonly failure: JsonEncodeFailure) {
    super(`a value couldn't be encoded: ${ENCODE_FAILURE_MESSAGES[failure]}`);
  }
}

/** A document that isn't JSON, or a value that isn't one of its type. */
export class JsonDecodeError extends Error {
  override readonly name = 'JsonDecodeError';

  constructor(
    readonly failure: string,
    readonly location: JsonLocation
  ) {
    super(`${location.describe()}: ${failure}`);
  }
}

/** A value that doesn't meet a requirement of its type. */
export class JsonValidationError extends Error {
  override readonly name = 'JsonValidationError';

  constructor(
    readonly error: ValidationError,
    readonly location: JsonLocation,
    description: string = ValidationError.describeRequirement(error.requirement)
  ) {
    super(`${location.describe()}: ${description}`);
  }
}

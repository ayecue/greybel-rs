import type { MemberTagContainer } from 'typedef-core';

import { JsonEncodeError, JsonEncodeFailure } from '../errors.js';
import type { JsonReader } from '../read/reader.js';
import type { JsonWriter } from '../write/writer.js';
import type { JsonEnumerationNamespace, JsonValueCodec } from './codec.js';

/**
 * An enumeration of the generated namespace `getType` returns once the module declares it: each member is a string of
 * its text, its `jsonTexts` entry or else its name. Writers of a minor before the one that added a member fail for it.
 */
export class JsonEnumerationCodec<T extends number> implements JsonValueCodec<T> {
  readonly name: string;
  readonly #getType: () => JsonEnumerationNamespace;

  constructor(name: string, getType: () => JsonEnumerationNamespace) {
    this.name = name;
    this.#getType = getType;
  }

  /** The string `member` of the enumeration `type` is written as: its `jsonTexts` entry or else its name. */
  static getMemberText(type: JsonEnumerationNamespace, member: MemberTagContainer): string {
    return type.jsonTexts?.get(member.value) ?? member.name;
  }

  getText(value: T): string {
    const type = this.#getType();
    const member = type.members.find((candidate) => candidate.value === value);

    if (member === undefined) throw new RangeError(`no member ${value} of \`${this.name}\``);

    return JsonEnumerationCodec.getMemberText(type, member);
  }

  write(writer: JsonWriter, value: T): void {
    const since = this.#getType().jsonAdditions?.get(value) ?? 0;

    if (writer.minor < since) throw new JsonEncodeError(JsonEncodeFailure.Unavailable);

    writer.writeString(this.getText(value));
  }

  read(reader: JsonReader): T {
    const text = reader.readString();
    const type = this.#getType();
    const member = type.members.find((candidate) => JsonEnumerationCodec.getMemberText(type, candidate) === text);

    if (member === undefined) throw reader.fail(`\`${text}\` isn't a member of \`${this.name}\``);

    return member.value as T;
  }
}

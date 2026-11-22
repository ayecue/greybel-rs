export type TagValue = boolean | number | bigint | string;

/** A generator tag of a declaration, field or member: `@name` or `@name(value)`. */
export class Tag {
  constructor(
    readonly name: string,
    readonly value?: TagValue
  ) {}

  static find(tags: readonly Tag[], name: string): Tag | undefined {
    return tags.find((tag) => tag.name === name);
  }

  static findAll(tags: readonly Tag[], name: string): Tag[] {
    return tags.filter((tag) => tag.name === name);
  }
}

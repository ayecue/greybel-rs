/** The path of a value from the document's value: a key or item index after the path of its container. */
export class JsonPath {
  static readonly DOCUMENT = new JsonPath(undefined, undefined);

  constructor(
    readonly parent: JsonPath | undefined,
    readonly segment: string | number | undefined
  ) {}

  /** The path as `programs[1].name`; keys other than letters, digits, `_` and `-` are written as `["key"]`. */
  describe(): string {
    return this.getSegments()
      .map((segment, index) => {
        if (typeof segment === 'number') return `[${segment}]`;
        if (!JsonPath.#isPlainKey(segment)) return `[${JSON.stringify(segment)}]`;

        return index === 0 ? segment : `.${segment}`;
      })
      .join('');
  }

  /** The keys and item indexes from the document's value, outermost first. */
  getSegments(): (string | number)[] {
    const segments: (string | number)[] = [];

    for (let path: JsonPath | undefined = this; path !== undefined; path = path.parent)
      if (path.segment !== undefined) segments.unshift(path.segment);

    return segments;
  }

  static #isPlainKey(key: string): boolean {
    return /^[\p{L}\p{N}_-]+$/u.test(key);
  }
}

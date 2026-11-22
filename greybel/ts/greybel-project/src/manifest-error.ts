/** Why a `greybel.json` can't be read, at a 1-based line and column of its text. */
export class ManifestError extends Error {
  readonly line: number;
  readonly column: number;

  constructor(message: string, line = 1, column = 1) {
    super(message);
    this.name = 'ManifestError';
    this.line = line;
    this.column = column;
  }
}

/** Why a profile can't be applied. */
export class ProfileError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'ProfileError';
  }
}

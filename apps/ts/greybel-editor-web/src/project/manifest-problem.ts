import { ProjectError } from 'greybel-project';

import { MANIFEST_PATH } from './content.js';
import type { PathResolver } from './paths.js';

export class ManifestProblem {
  readonly path: string;
  readonly message: string;
  readonly line: number;
  readonly column: number;

  constructor(path: string, message: string, line: number, column: number) {
    this.path = path;
    this.message = message;
    this.line = line;
    this.column = column;
  }

  /** The problem greybel-project's `ProjectError` describes; another error is placed on line 1 of `greybel.json`. */
  static create(error: unknown, paths: PathResolver): ManifestProblem {
    if (!(error instanceof ProjectError)) {
      return new ManifestProblem(MANIFEST_PATH, error instanceof Error ? error.message : String(error), 1, 1);
    }

    return new ManifestProblem(paths.toPath(error.uri) ?? MANIFEST_PATH, error.reason, error.line, error.column);
  }

  toString(): string {
    return `${this.path}: ${this.message} (line ${this.line}, column ${this.column})`;
  }
}

import { Requirement, REQUIREMENT_MESSAGES } from './requirement.js';

/**
 * A value that violates a requirement of its declared type. `path` contains each field index within its container, list
 * item index or record entry index, from outermost to innermost; it is empty for the validated value itself.
 */
export class ValidationError extends Error {
  override readonly name = 'ValidationError';

  constructor(
    readonly requirement: Requirement,
    readonly path: readonly number[] = []
  ) {
    super(`${REQUIREMENT_MESSAGES[requirement]} at [${path.join(', ')}]`);
  }

  static describeRequirement(requirement: Requirement): string {
    return REQUIREMENT_MESSAGES[requirement];
  }

  /** `requirement` with the minimum or maximum `bound` it names, such as "below the minimum of 1000". */
  static describeBound(requirement: Requirement, bound: number | bigint): string {
    switch (requirement) {
      case Requirement.MinLength:
        return `fewer bytes, items or entries than the ${bound} required`;
      case Requirement.MaxLength:
        return `more bytes, items or entries than the ${bound} allowed`;
      case Requirement.Minimum:
        return `below the minimum of ${bound}`;
      case Requirement.Maximum:
        return `above the maximum of ${bound}`;
      case Requirement.Pattern:
        return REQUIREMENT_MESSAGES[requirement];
    }
  }
}

import type { BinaryReader } from 'typecast-binary';
import { Requirement, Violation } from '../../definition.generated.js';
import { ChannelError } from '../../errors.js';

export class Validation {
  static createInvalid(requirement: Requirement): ChannelError<never> {
    return ChannelError.createInvalid(new Violation({ path: [], requirement }));
  }

  static prepareBody(validating: boolean, limit: number, body: BinaryReader): void {
    if (!validating) return;
    if (body.end - body.offset > limit) throw Validation.createInvalid(Requirement.Limit);
    body.validates = true;
  }

  static validateItem(validating: boolean, items: readonly [number, number], count: number): void {
    if (validating && count > items[1]) throw Validation.createInvalid(Requirement.MaxLength);
  }

  static validateEnd(validating: boolean, items: readonly [number, number], count: number): void {
    if (validating && count < items[0]) throw Validation.createInvalid(Requirement.MinLength);
  }
}

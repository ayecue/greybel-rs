export enum EncodeFailure {
  /** The value's variant or member is newer than the minor version written. */
  Unavailable
}

const ENCODE_FAILURE_MESSAGES: Readonly<Record<EncodeFailure, string>> = {
  [EncodeFailure.Unavailable]: "the version written doesn't declare the value"
};

export class EncodeError extends Error {
  override readonly name = 'EncodeError';

  constructor(readonly failure: EncodeFailure) {
    super(ENCODE_FAILURE_MESSAGES[failure]);
  }
}

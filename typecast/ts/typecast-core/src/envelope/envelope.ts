/** Where a record lies in a byte stream: its bytes at `start..end`, and the stream continues at `next`. */
export interface RecordSpan {
  readonly start: number;
  readonly end: number;
  readonly next: number;
}

/**
 * How a codec frames each record of a byte stream: a header before it and a footer after it, such as the length
 * of a binary record or the newline after a JSON record.
 */
export interface Envelope {
  /** The most bytes {@link createHeader} writes. */
  readonly maxHeaderBytes: number;
  /** The longest record a header of at most {@link maxHeaderBytes} frames. */
  readonly maxRecordBytes: number;
  /** The bytes written after a record. */
  readonly footer: Uint8Array;

  createHeader(length: number): Uint8Array;

  /**
   * The record starting at `start` of `bytes`, which are read up to `end`, or `undefined` while it is incomplete.
   *
   * @throws {StreamError} for a record longer than `maxLength` or a malformed header.
   */
  findRecord(bytes: Uint8Array, start: number, end: number, maxLength: number): RecordSpan | undefined;
}

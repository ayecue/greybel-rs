import { StreamError, type Envelope, type RecordSpan } from 'typecast-core';

const NEWLINE = 0x0a;

/** Frames each JSON record with a newline footer, and no header; compact JSON contains no newline. */
export class NewlineEnvelope implements Envelope {
  static readonly instance = new NewlineEnvelope();

  readonly maxHeaderBytes = 0;
  readonly maxRecordBytes = Number.MAX_SAFE_INTEGER;
  readonly footer = Uint8Array.of(NEWLINE);

  private constructor() {}

  createHeader(): Uint8Array {
    return new Uint8Array(0);
  }

  findRecord(bytes: Uint8Array, start: number, end: number, maxLength: number): RecordSpan | undefined {
    const searchEnd = Math.min(end, start + maxLength + 1);
    const newline = bytes.subarray(start, searchEnd).indexOf(NEWLINE);

    if (newline >= 0) return { start, end: start + newline, next: start + newline + 1 };

    if (end - start > maxLength) throw StreamError.createRecordSize(end - start, maxLength);

    return undefined;
  }
}

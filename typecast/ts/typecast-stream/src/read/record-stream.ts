import { StreamError, type Envelope } from 'typecast-core';

const FIRST_CAPACITY = 4 * 1024;

/**
 * Reads the records of a byte stream that an {@link Envelope} frames, from reads of any size, retaining an
 * incomplete record until its remainder is read.
 */
export class RecordStream {
  static readonly DEFAULT_MAX_RECORD_BYTES = 64 * 1024 * 1024;

  readonly #envelope: Envelope;
  readonly #maxRecordBytes: number;
  #buffer: Uint8Array | undefined;
  #start = 0;
  #end = 0;

  constructor(envelope: Envelope, maxRecordBytes = RecordStream.DEFAULT_MAX_RECORD_BYTES) {
    this.#envelope = envelope;
    this.#maxRecordBytes = Math.min(maxRecordBytes, envelope.maxRecordBytes);
  }

  static enclose(envelope: Envelope, record: Uint8Array): Uint8Array<ArrayBuffer> {
    const header = envelope.createHeader(record.byteLength);
    const data = new Uint8Array(header.byteLength + record.byteLength + envelope.footer.byteLength);

    data.set(header);
    data.set(record, header.byteLength);
    data.set(envelope.footer, header.byteLength + record.byteLength);

    return data;
  }

  /**
   * Calls `receive` for each record of `bytes`, which contains complete framed records.
   *
   * @throws {StreamError} for a record that is too long, badly framed, or incomplete.
   */
  static split(
    envelope: Envelope,
    bytes: Uint8Array,
    receive: (record: Uint8Array) => void,
    maxRecordBytes = RecordStream.DEFAULT_MAX_RECORD_BYTES
  ): void {
    let at = 0;

    while (at < bytes.byteLength) {
      const span = envelope.findRecord(bytes, at, bytes.byteLength, maxRecordBytes);

      if (span === undefined) throw StreamError.createIncomplete();
      receive(bytes.subarray(span.start, span.end));
      at = span.next;
    }
  }

  /**
   * Calls `receive` for each complete record of `bytes`, retaining an incomplete trailing record. Records of `bytes`
   * are passed without copying them when nothing was retained before.
   *
   * @throws {StreamError} for a record that is too long or badly framed, then resets the stream.
   */
  process(bytes: Uint8Array, receive: (record: Uint8Array) => void): void {
    if (this.#start === this.#end) {
      const read = this.#readRecords(bytes, 0, bytes.byteLength, receive, false);

      if (read < bytes.byteLength) this.#append(bytes.subarray(read));

      return;
    }

    const buffer = this.#append(bytes);

    try {
      this.#start = this.#readRecords(buffer, this.#start, this.#end, receive, true);
    } catch (error) {
      this.#start = this.#end = 0;
      throw error;
    }

    if (this.#start !== this.#end) return;
    this.#start = this.#end = 0;
  }

  #readRecords(
    bytes: Uint8Array,
    start: number,
    end: number,
    receive: (record: Uint8Array) => void,
    copies: boolean
  ): number {
    let at = start;

    for (;;) {
      const span = this.#envelope.findRecord(bytes, at, end, this.#maxRecordBytes);

      if (span === undefined) {
        if (end - at > this.#maxRecordBytes + this.#envelope.maxHeaderBytes)
          throw StreamError.createRecordSize(end - at, this.#maxRecordBytes);

        return at;
      }

      receive(copies ? bytes.slice(span.start, span.end) : bytes.subarray(span.start, span.end));
      at = span.next;
    }
  }

  #append(bytes: Uint8Array): Uint8Array {
    let buffer = (this.#buffer ??= new Uint8Array(FIRST_CAPACITY));
    const unread = this.#end - this.#start;

    if (this.#end + bytes.byteLength > buffer.byteLength) {
      const requiredLength = unread + bytes.byteLength;
      let capacity = buffer.byteLength;

      while (capacity < requiredLength) capacity *= 2;
      if (capacity === buffer.byteLength) {
        buffer.copyWithin(0, this.#start, this.#end);
      } else {
        const largerBuffer = new Uint8Array(capacity);

        largerBuffer.set(buffer.subarray(this.#start, this.#end));
        buffer = this.#buffer = largerBuffer;
      }

      this.#start = 0;
      this.#end = unread;
    }

    buffer.set(bytes, this.#end);
    this.#end += bytes.byteLength;

    return buffer;
  }
}

/** A byte stream whose records aren't framed correctly. */
export class StreamError extends RangeError {
  static createRecordSize(length: number, maximum: number): StreamError {
    return new StreamError(`a record of ${length} bytes is longer than ${maximum}`);
  }

  static createHeaderSize(maximum: number): StreamError {
    return new StreamError(`a record's header takes more than ${maximum} bytes`);
  }

  static createIncomplete(): StreamError {
    return new StreamError('the bytes end inside a record');
  }

  override name = 'StreamError';
}

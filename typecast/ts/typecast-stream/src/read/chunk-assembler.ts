export enum ChunkOutcomeKind {
  /** The record has more chunks. */
  Incomplete,
  Complete,
  /** The record was refused or outgrew its limit; its chunks are dropped up to its last one. */
  Refusal
}

export type ChunkOutcome =
  | { readonly kind: ChunkOutcomeKind.Incomplete }
  | { readonly kind: ChunkOutcomeKind.Complete; readonly bytes: Uint8Array }
  | { readonly kind: ChunkOutcomeKind.Refusal };

const INCOMPLETE: ChunkOutcome = { kind: ChunkOutcomeKind.Incomplete };
const REFUSAL: ChunkOutcome = { kind: ChunkOutcomeKind.Refusal };

/** Joins the chunks of a record split for transmission: chunks are added in order, the last one flagged. */
export class ChunkAssembler {
  #bytes: Uint8Array | undefined;
  #length = 0;
  #refuses = false;

  /**
   * Adds `chunk`, the record's last when `ends`. `readLimit` reads the first chunk of each record and returns the most
   * bytes the record may take, or `undefined` to refuse it.
   */
  add(chunk: Uint8Array, ends: boolean, readLimit: (first: Uint8Array) => number | undefined): ChunkOutcome {
    if (this.#bytes === undefined && !this.#refuses) {
      const limit = readLimit(chunk);

      if (limit === undefined) this.#refuses = true;
      else this.#bytes = new Uint8Array(limit);
    }

    const bytes = this.#bytes;

    if (bytes === undefined || this.#length + chunk.byteLength > bytes.byteLength) {
      this.#bytes = undefined;
      this.#length = 0;
      this.#refuses = !ends;

      return REFUSAL;
    }

    bytes.set(chunk, this.#length);
    this.#length += chunk.byteLength;
    if (!ends) return INCOMPLETE;

    const record = bytes.subarray(0, this.#length);

    this.clear();

    return { kind: ChunkOutcomeKind.Complete, bytes: record };
  }

  /** Drops the chunks of the current record. */
  clear(): void {
    this.#bytes = undefined;
    this.#length = 0;
    this.#refuses = false;
  }
}

import { ChunkOutcomeKind, type ChunkAssembler } from '../../src/index.js';

export function addAll(
  assembler: ChunkAssembler,
  chunks: [number[], boolean][],
  readLimit: (first: Uint8Array) => number | undefined
) {
  return chunks.map(([chunk, ends]) => {
    const outcome = assembler.add(new Uint8Array(chunk), ends, readLimit);

    return outcome.kind === ChunkOutcomeKind.Complete ? [...outcome.bytes] : ChunkOutcomeKind[outcome.kind];
  });
}

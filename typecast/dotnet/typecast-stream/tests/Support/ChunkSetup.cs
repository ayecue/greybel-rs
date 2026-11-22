using Typecast.Stream.Read;

namespace Typecast.Stream.Tests.Support;

public static class ChunkSetup
{
    public static object[] AddAll(
        ChunkAssembler assembler,
        (byte[] Chunk, bool Ends)[] chunks,
        Func<byte[], int?> readLimit
    ) =>
        chunks
            .Select(chunk => assembler.Add(chunk.Chunk, chunk.Ends, readLimit))
            .Select(outcome =>
                outcome.Kind == ChunkOutcomeKind.Complete ? (object)outcome.Bytes! : outcome.Kind
            )
            .ToArray();
}

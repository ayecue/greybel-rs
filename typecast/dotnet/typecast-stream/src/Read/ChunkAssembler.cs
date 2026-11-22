#nullable enable
using System;

namespace Typecast.Stream.Read;

/// <summary>Joins the chunks of a record split for transmission: chunks are added in order, the last one flagged.</summary>
public sealed class ChunkAssembler
{
    private byte[]? bytes;
    private int length;
    private bool refuses;

    /// <summary>
    /// Adds <paramref name="chunk"/>, the record's last when <paramref name="ends"/>. <paramref name="readLimit"/> reads
    /// the first chunk of each record and returns the most bytes the record may take, or <c>null</c> to refuse it.
    /// </summary>
    public ChunkOutcome Add(byte[] chunk, bool ends, Func<byte[], int?> readLimit)
    {
        if (bytes == null && !refuses)
        {
            var limit = readLimit(chunk);
            if (limit == null)
            {
                refuses = true;
            }
            else
            {
                bytes = new byte[limit.Value];
            }
        }
        if (bytes == null || length + chunk.Length > bytes.Length)
        {
            bytes = null;
            length = 0;
            refuses = !ends;
            return ChunkOutcome.Refusal;
        }
        Array.Copy(chunk, 0, bytes, length, chunk.Length);
        length += chunk.Length;
        if (!ends)
        {
            return ChunkOutcome.Incomplete;
        }
        var record = bytes.Length == length ? bytes : bytes.AsSpan(0, length).ToArray();
        Clear();
        return ChunkOutcome.CreateComplete(record);
    }

    /// <summary>Drops the chunks of the current record.</summary>
    public void Clear()
    {
        bytes = null;
        length = 0;
        refuses = false;
    }
}

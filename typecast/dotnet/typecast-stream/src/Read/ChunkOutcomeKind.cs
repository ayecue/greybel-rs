#nullable enable
using System;

namespace Typecast.Stream.Read;

public enum ChunkOutcomeKind
{
    Incomplete,
    Complete,

    /// <summary>The record's chunks through its final chunk are discarded.</summary>
    Refusal,
}

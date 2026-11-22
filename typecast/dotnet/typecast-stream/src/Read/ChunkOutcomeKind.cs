#nullable enable
using System;

namespace Typecast.Stream.Read;

public enum ChunkOutcomeKind
{
    /// <summary>The record has more chunks.</summary>
    Incomplete,
    Complete,

    /// <summary>The record was refused or outgrew its limit; its chunks are dropped up to its last one.</summary>
    Refusal,
}

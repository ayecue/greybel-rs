#nullable enable
using System.Collections.Generic;

namespace Typecast.Json.Read;

/// <summary>The state of an object being read: its offset, whether its entries are read, and the keys skipped.</summary>
public struct JsonObjectScope
{
    internal JsonObjectScope(int offset, bool isDone)
    {
        Offset = offset;
        IsDone = isDone;
        Count = 0;
        SkipKeys = null;
    }

    /// <summary>The offset of the object, where an error of the object itself is reported.</summary>
    public int Offset { get; }

    public int Count { get; internal set; }

    internal bool IsDone { get; set; }

    internal List<string>? SkipKeys { get; set; }
}

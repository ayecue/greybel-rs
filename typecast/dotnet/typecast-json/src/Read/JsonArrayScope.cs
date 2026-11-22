#nullable enable

namespace Typecast.Json.Read;

/// <summary>The state of an array being read: whether its items are read, and how many were.</summary>
public struct JsonArrayScope
{
    internal JsonArrayScope(bool isDone)
    {
        IsDone = isDone;
        Count = 0;
    }

    internal bool IsDone { get; set; }

    public int Count { get; internal set; }
}

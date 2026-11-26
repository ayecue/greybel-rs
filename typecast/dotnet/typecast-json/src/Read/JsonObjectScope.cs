#nullable enable
namespace Typecast.Json.Read;

/// <summary>The state of an object being read: its offset and whether its entries are read.</summary>
public struct JsonObjectScope
{
    internal JsonObjectScope(int offset, bool isDone)
    {
        Offset = offset;
        IsDone = isDone;
        Count = 0;
    }

    /// <summary>The offset of the object, where an error of the object itself is reported.</summary>
    public int Offset { get; }

    public int Count { get; internal set; }

    internal bool IsDone { get; set; }
}

#nullable enable
using System.Collections.Generic;
using System.Text;
using System.Text.RegularExpressions;
using Typecast.Json.Write;

namespace Typecast.Json.Read;

/// <summary>The path from the document's value to the value being read: the key or item index of each enclosing entry.</summary>
internal sealed class JsonPath
{
    private static readonly Regex PlainKey = new(@"^[\p{L}\p{N}_-]+$");

    private readonly List<(string? Key, int Index)> segments = new();

    public void PushKey(string key) => segments.Add((key, 0));

    public void PushIndex(int index) => segments.Add((null, index));

    /// <summary>Replaces the last segment, the index of the item before.</summary>
    public void SetIndex(int index) => segments[segments.Count - 1] = (null, index);

    public void Pop() => segments.RemoveAt(segments.Count - 1);

    /// <summary>The path as <c>programs[1].name</c>; keys other than letters, digits, <c>_</c> and <c>-</c> are written as <c>["key"]</c>.</summary>
    public override string ToString()
    {
        var text = new StringBuilder();

        for (var position = 0; position < segments.Count; position++)
        {
            var (key, index) = segments[position];

            if (key == null)
            {
                text.Append('[').Append(index).Append(']');
            }
            else if (!PlainKey.IsMatch(key))
            {
                text.Append('[').Append(JsonWriter.FormatString(key)).Append(']');
            }
            else
            {
                text.Append(position == 0 ? key : $".{key}");
            }
        }

        return text.ToString();
    }
}

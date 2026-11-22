#nullable enable
using Typecast.Json.Read;

namespace Typecast.Json.Values;

/// <summary>How the keys of a record are written as and read from the text of object keys.</summary>
public interface IJsonKeyCodec<T>
{
    string GetText(T key);

    /// <summary>The key of the text <paramref name="text"/> of the entry <paramref name="reader"/> is at.</summary>
    T ReadKey(JsonReader reader, string text);
}

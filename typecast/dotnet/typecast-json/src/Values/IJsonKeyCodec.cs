#nullable enable
using Typecast.Json.Read;

namespace Typecast.Json.Values;

public interface IJsonKeyCodec<T>
{
    string GetText(T key);

    T ReadKey(JsonReader reader, string text);
}

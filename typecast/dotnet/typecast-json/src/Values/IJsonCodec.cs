#nullable enable
using System;
using Typecast.Json.Read;
using Typecast.Json.Write;

namespace Typecast.Json.Values;

public interface IJsonCodec<T>
{
    void Write(JsonWriter writer, T value);

    T Read(JsonReader reader);
}

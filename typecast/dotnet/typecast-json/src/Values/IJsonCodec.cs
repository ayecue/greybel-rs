#nullable enable
using System;
using Typecast.Json.Read;
using Typecast.Json.Write;

namespace Typecast.Json.Values;

/// <summary>How one type's values are written as and read from JSON.</summary>
public interface IJsonCodec<T>
{
    void Write(JsonWriter writer, T value);

    T Read(JsonReader reader);
}

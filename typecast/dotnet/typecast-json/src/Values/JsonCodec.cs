#nullable enable
using System;
using Typecast.Json.Read;
using Typecast.Json.Write;

namespace Typecast.Json.Values;

/// <summary>The codec of a type from its write and read functions, such as a generated class's members.</summary>
public sealed class JsonCodec<T> : IJsonCodec<T>
{
    private readonly Action<JsonWriter, T> write;
    private readonly Func<JsonReader, T> read;

    public JsonCodec(Action<JsonWriter, T> write, Func<JsonReader, T> read)
    {
        this.write = write;
        this.read = read;
    }

    public void Write(JsonWriter writer, T value) => write(writer, value);

    public T Read(JsonReader reader) => read(reader);
}

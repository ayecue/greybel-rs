#nullable enable
using Typecast.Json.Read;
using Typecast.Json.Values;
using Typecast.Json.Write;

namespace GreyHackMessageHook.Payloads;

/// <summary>The JSON text of one payload of the context messages' <c>bytes</c> fields.</summary>
public sealed class PayloadCodec<T>
{
    private readonly IJsonCodec<T> codec;

    public PayloadCodec(IJsonCodec<T> codec)
    {
        this.codec = codec;
    }

    public string Write(T value)
    {
        var writer = new JsonWriter();

        codec.Write(writer, value);

        return writer.GetText();
    }

    /// <summary>The value of <paramref name="text"/>, or <paramref name="fallback"/> for an empty text.</summary>
    /// <exception cref="Typecast.Json.Errors.JsonDecodeException">The text isn't a value of the payload.</exception>
    public T Read(string text, T fallback) =>
        string.IsNullOrWhiteSpace(text)
            ? fallback
            : JsonReader.Parse(text).ReadDocument(codec.Read);
}

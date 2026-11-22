#nullable enable
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Numerics;
using System.Text;
using Typecast.Json.Read;
using Typedef.Core.Validation;

namespace Typecast.Json.Values;

/// <summary>The codecs of typedef's types, and codecs that check requirements when the reader validates.</summary>
public static partial class JsonValue
{
    public static readonly IJsonCodec<bool> Bool = new JsonCodec<bool>(
        (writer, value) => writer.WriteBool(value),
        reader => reader.ReadBool()
    );

    /// <summary>A code point, written as a string of one character.</summary>
    public static readonly IJsonCodec<int> Char = new JsonCodec<int>(
        (writer, value) => writer.WriteString(char.ConvertFromUtf32(value)),
        ReadChar
    );

    public static readonly IJsonCodec<string> String = new JsonCodec<string>(
        (writer, value) => writer.WriteString(value),
        reader => reader.ReadString()
    );

    /// <summary>Bytes, written as a base64 string.</summary>
    public static readonly IJsonCodec<byte[]> Bytes = new JsonCodec<byte[]>(
        (writer, value) => writer.WriteString(Convert.ToBase64String(value)),
        ReadBytes
    );

    private static readonly UTF8Encoding Utf8 = new(false, false);

    private static int ReadChar(JsonReader reader)
    {
        var text = reader.ReadString();
        var length = text.Length > 1 && char.IsSurrogatePair(text, 0) ? 2 : 1;

        if (text.Length != length)
        {
            throw reader.Fail("expected one character, not a string of another length");
        }

        return char.ConvertToUtf32(text, 0);
    }

    private static byte[] ReadBytes(JsonReader reader)
    {
        var text = reader.ReadString();

        try
        {
            return Convert.FromBase64String(text);
        }
        catch (FormatException)
        {
            throw reader.Fail("the string isn't base64");
        }
    }
}

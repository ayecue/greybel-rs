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

public static partial class JsonValue
{
    public static readonly IJsonCodec<byte> U8 = CreateInteger(
        byte.MinValue,
        byte.MaxValue,
        value => (byte)value
    );

    public static readonly IJsonCodec<ushort> U16 = CreateInteger(
        ushort.MinValue,
        ushort.MaxValue,
        value => (ushort)value
    );

    public static readonly IJsonCodec<uint> U32 = CreateInteger(
        uint.MinValue,
        uint.MaxValue,
        value => (uint)value
    );

    public static readonly IJsonCodec<sbyte> I8 = CreateInteger(
        sbyte.MinValue,
        sbyte.MaxValue,
        value => (sbyte)value
    );

    public static readonly IJsonCodec<short> I16 = CreateInteger(
        short.MinValue,
        short.MaxValue,
        value => (short)value
    );

    public static readonly IJsonCodec<int> I32 = CreateInteger(
        int.MinValue,
        int.MaxValue,
        value => (int)value
    );

    /// <summary>A 64-bit integer, written as a string: JSON numbers lose their precision above 2^53 in most readers.</summary>
    public static readonly IJsonCodec<ulong> U64 = CreateWideInteger(
        ulong.MinValue,
        ulong.MaxValue,
        value => (ulong)value
    );

    /// <summary>A 64-bit integer, written as a string: JSON numbers lose their precision above 2^53 in most readers.</summary>
    public static readonly IJsonCodec<long> I64 = CreateWideInteger(
        long.MinValue,
        long.MaxValue,
        value => (long)value
    );

    public static readonly IJsonCodec<float> F32 = new JsonCodec<float>(
        (writer, value) => writer.WriteSingle(value),
        reader => (float)ReadFinite(reader, float.MaxValue)
    );

    public static readonly IJsonCodec<double> F64 = new JsonCodec<double>(
        (writer, value) => writer.WriteDouble(value),
        reader => ReadFinite(reader, double.MaxValue)
    );

    private const int MaxExactDigits = 18;

    private static IJsonCodec<T> CreateInteger<T>(long min, long max, Func<long, T> convert)
        where T : IConvertible =>
        new JsonCodec<T>(
            (writer, value) => writer.WriteInteger(value.ToInt64(CultureInfo.InvariantCulture)),
            reader => convert((long)ReadIntegralNumber(reader, reader.ReadNumber(), min, max))
        );

    private static IJsonCodec<T> CreateWideInteger<T>(
        BigInteger min,
        BigInteger max,
        Func<BigInteger, T> convert
    )
        where T : IFormattable =>
        new JsonCodec<T>(
            (writer, value) =>
                writer.WriteString(value.ToString(null, CultureInfo.InvariantCulture)),
            reader => convert(ReadInteger(reader, reader.ReadString(), min, max))
        );

    /// <summary>
    /// The integer of a number; a number written with a fraction or an exponent is read when its value is an integer,
    /// as <c>JSON.parse</c> reads it: <c>1.0</c> and <c>1e2</c> are 1 and 100.
    /// </summary>
    private static BigInteger ReadIntegralNumber(
        JsonReader reader,
        string text,
        BigInteger min,
        BigInteger max
    )
    {
        if (text.IndexOfAny(['.', 'e', 'E']) < 0)
        {
            return ReadInteger(reader, text, min, max);
        }

        var number = double.Parse(text, NumberStyles.Float, CultureInfo.InvariantCulture);

        if (double.IsInfinity(number))
        {
            throw reader.Fail("the number is out of range");
        }

        if (Math.Floor(number) != number)
        {
            throw reader.Fail("expected an integer, not a fraction");
        }

        var value = new BigInteger(number);

        if (value < min || value > max)
        {
            throw reader.Fail("the number is out of range");
        }

        return value;
    }

    private static BigInteger ReadInteger(
        JsonReader reader,
        string text,
        BigInteger min,
        BigInteger max
    )
    {
        var start = text.Length > 0 && text[0] == '-' ? 1 : 0;

        if (!IsInteger(text, start))
        {
            throw reader.Fail("expected an integer, not a fraction");
        }

        var value =
            text.Length - start <= MaxExactDigits
                ? ParseDigits(text, start)
                : BigInteger.Parse(
                    text,
                    NumberStyles.AllowLeadingSign,
                    CultureInfo.InvariantCulture
                );

        if (value < min || value > max)
        {
            throw reader.Fail("the number is out of range");
        }

        return value;
    }

    /// <summary>The integer of <paramref name="text"/>, digits after a sign of <paramref name="start"/> characters.</summary>
    private static long ParseDigits(string text, int start)
    {
        var value = 0L;

        for (var position = start; position < text.Length; position++)
        {
            value = value * 10 + (text[position] - '0');
        }

        return start == 1 ? -value : value;
    }

    /// <summary>Whether <paramref name="text"/> is a JSON number without a fraction or exponent, after a sign of <paramref name="start"/> characters.</summary>
    private static bool IsInteger(string text, int start)
    {
        if (text.Length == start || (text.Length > start + 1 && text[start] == '0'))
        {
            return false;
        }

        for (var position = start; position < text.Length; position++)
        {
            if (text[position] is < '0' or > '9')
            {
                return false;
            }
        }

        return true;
    }

    private static double ReadFinite(JsonReader reader, double max)
    {
        var value = double.Parse(
            reader.ReadNumber(),
            NumberStyles.Float,
            CultureInfo.InvariantCulture
        );

        if (double.IsInfinity(value) || Math.Abs(value) > max)
        {
            throw reader.Fail("the number is out of range");
        }

        return value;
    }
}

#nullable enable
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace Typecast.Termbase.Write;

/// <summary>
/// Writes values as two texts: their numbers, decimal and separated by commas, and the characters of their strings
/// and unit lists, concatenated.
/// </summary>
public sealed class TermbaseWriter
{
    public const ushort NewestMinor = ushort.MaxValue;

    private const int First = 0x4000;
    private const ulong Continuation = 0x4000;
    private const ulong Payload = 0x3fff;
    private const int PayloadBits = 14;

    /// <summary>Throws for a lone surrogate, which readers reject.</summary>
    private static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);

    private readonly StringBuilder values = new StringBuilder();
    private readonly StringBuilder buffer = new StringBuilder();

    public ushort Minor { get; set; } = NewestMinor;

    public string Values => values.ToString();

    public string Buffer => buffer.ToString();

    public void WriteBool(bool value) => WriteI64(value ? 1 : 0);

    public void WriteU8(byte value) => WriteI64(value);

    public void WriteU16(ushort value) => WriteI64(value);

    public void WriteU32(uint value) => WriteI64(value);

    public void WriteU64(ulong value)
    {
        WriteSeparator();
        values.Append(value.ToString(CultureInfo.InvariantCulture));
    }

    public void WriteI8(sbyte value) => WriteI64(value);

    public void WriteI16(short value) => WriteI64(value);

    public void WriteI32(int value) => WriteI64(value);

    public void WriteI64(long value)
    {
        WriteSeparator();
        values.Append(value.ToString(CultureInfo.InvariantCulture));
    }

    /// <summary>A finite number as the shortest decimal that reads back as the same double, without an exponent.</summary>
    public void WriteF64(double value)
    {
        if (double.IsNaN(value) || double.IsInfinity(value))
        {
            throw new ArgumentException("a number isn't finite", nameof(value));
        }
        WriteSeparator();
        values.Append(FloatText.Write(value));
    }

    public void WriteLength(int length)
    {
        if (length < 0)
        {
            throw new ArgumentOutOfRangeException(nameof(length));
        }
        WriteI64(length);
    }

    /// <summary>The string's length in UTF-16 units as a number, its text in the strings.</summary>
    public void WriteString(string value)
    {
        Utf8.GetByteCount(value);
        WriteLength(value.Length);
        buffer.Append(value);
    }

    public void WriteUnits(IReadOnlyList<byte> values) => WriteUnits(values, value => value);

    public void WriteUnits(IReadOnlyList<ushort> values) => WriteUnits(values, value => value);

    public void WriteUnits(IReadOnlyList<uint> values) => WriteUnits(values, value => value);

    /// <summary>Each value as a varuint of termbase units in the strings, with the count of units as a number.</summary>
    private void WriteUnits<T>(IReadOnlyList<T> values, Func<T, ulong> convert)
    {
        var start = buffer.Length;
        foreach (var item in values)
        {
            var value = convert(item);
            while (value > Payload)
            {
                buffer.Append((char)(First + (int)((value & Payload) | Continuation)));
                value >>= PayloadBits;
            }
            buffer.Append((char)(First + (int)value));
        }
        WriteLength(buffer.Length - start);
    }

    private void WriteSeparator()
    {
        if (values.Length > 0)
        {
            values.Append(',');
        }
    }
}

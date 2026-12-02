#nullable enable
using System;
using System.Collections.Generic;
using System.Text;
using Typecast.Core.Imports;
using Typecast.Termbase.Values;
using Typedef.Core.Validation;

namespace Typecast.Termbase.Write;

public sealed class TermbaseWriter
{
    public const ushort NewestMinor = ushort.MaxValue;

    private const int First = 0x4000;
    private const int Count = 0x8000;
    private const ushort Continuation = 0x4000;
    private const ushort Payload = 0x3fff;
    private const int PayloadBits = 14;
    private const int UnitBits = 15;

    public static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);

    private readonly StringBuilder text;
    private List<int>? path;

    public TermbaseWriter(int capacity = 256)
    {
        text = new StringBuilder(Math.Max(capacity, 16));
    }

    public ushort Minor { get; set; } = NewestMinor;

    public ushort EnterImportMinor(params ushort[] minors)
    {
        var importerMinor = Minor;
        Minor = new ImportMinorMapping(minors).Resolve(importerMinor);
        return importerMinor;
    }

    public bool Validates { get; private set; }

    public int Size => text.Length;

    public void WriteUnit(ushort value)
    {
        if (value >= Count)
        {
            throw new ArgumentOutOfRangeException(nameof(value));
        }
        text.Append((char)(First + value));
    }

    private void WriteByte(byte value) => WriteUnit(value);

    public void WriteFlags(ushort flags) => WriteUnit(flags);

    public void Validate(bool validates)
    {
        Validates = validates;
        path?.Clear();
    }

    public void Enter(int position)
    {
        if (Validates)
        {
            path = FieldValidation.Enter(path, position);
        }
    }

    public void Advance()
    {
        if (Validates)
        {
            FieldValidation.Advance(path);
        }
    }

    public void Exit()
    {
        if (Validates && path != null && path.Count > 0)
        {
            path.RemoveAt(path.Count - 1);
        }
    }

    public void WriteValidatedLength(int length, long min, long max)
    {
        if (Validates)
        {
            FieldValidation.ValidateLength(path, length, min, max);
        }
        WriteLength(length);
    }

    public void WriteValidatedString(string value, long min, long max, Pattern? pattern)
    {
        var bytes = Utf8.GetBytes(value);
        if (Validates)
        {
            FieldValidation.ValidateLength(path, value.Length, min, max);
            FieldValidation.ValidateMatch(path, pattern, bytes);
        }
        WriteLength(value.Length);
        text.Append(value);
    }

    public void WriteValidatedBytes(byte[] value, long min, long max)
    {
        if (Validates)
        {
            FieldValidation.ValidateLength(path, value.Length, min, max);
        }
        WriteBytes(value);
    }

    public long ValidateRange(long value, long min, long max) =>
        Validates ? FieldValidation.ValidateRange(path, value, min, max) : value;

    public ulong ValidateRange(ulong value, ulong min, ulong max) =>
        Validates ? FieldValidation.ValidateRange(path, value, min, max) : value;

    public double ValidateRange(double value, double min, double max) =>
        Validates ? FieldValidation.ValidateRange(path, value, min, max) : value;

    public void WriteBytes(byte[] value)
    {
        WriteLength(value.Length);
        foreach (var item in value)
        {
            WriteByte(item);
        }
    }

    public void WriteBool(bool value) => WriteUnit(value ? (ushort)1 : (ushort)0);

    public void WriteVaruint(ulong value)
    {
        while (value > Payload)
        {
            WriteUnit((ushort)((value & Payload) | Continuation));
            value >>= PayloadBits;
        }
        WriteUnit((ushort)value);
    }

    public void WriteVarint(long value) => WriteVaruint(EncodeZigzag(value));

    public void WriteLength(int length)
    {
        if (length < 0)
        {
            throw new ArgumentOutOfRangeException(nameof(length));
        }
        WriteVaruint((ulong)length);
    }

    public void WriteString(string value)
    {
        Utf8.GetByteCount(value);
        WriteLength(value.Length);
        text.Append(value);
    }

    public void WriteChar(int value)
    {
        if (value < 0 || value > 0x10ffff || (value >= 0xd800 && value <= 0xdfff))
        {
            throw new ArgumentOutOfRangeException(
                nameof(value),
                $"{value} is not a Unicode scalar value"
            );
        }
        WriteVaruint((ulong)value);
    }

    public void WriteU8(byte value) => WriteByte(value);

    public void WriteI8(sbyte value) => WriteByte(unchecked((byte)value));

    public void WriteU16(ushort value) => WriteVaruint(value);

    public void WriteU32(uint value) => WriteVaruint(value);

    public void WriteU64(ulong value) => WriteVaruint(value);

    public void WriteI16(short value) => WriteVarint(value);

    public void WriteI32(int value) => WriteVarint(value);

    public void WriteI64(long value) => WriteVarint(value);

    private static ulong EncodeZigzag(long value) =>
        unchecked((ulong)((value << 1) ^ (value >> 63)));

    public void WriteF32(float value) =>
        WriteFixed32(unchecked((uint)BitConverter.SingleToInt32Bits(value)));

    public void WriteF64(double value) =>
        WriteFixed64(unchecked((ulong)BitConverter.DoubleToInt64Bits(value)));

    public void WriteFixed32(uint value) => WriteBits(value, 32);

    public void WriteFixed64(ulong value) => WriteBits(value, 64);

    private void WriteBits(ulong value, int bits)
    {
        var shift = 0;
        while (shift < bits)
        {
            var width = Math.Min(UnitBits, bits - shift);
            var mask = (1UL << width) - 1;
            WriteUnit((ushort)((value >> shift) & mask));
            shift += width;
        }
    }

    public void Truncate(int length)
    {
        if (length < text.Length)
        {
            text.Length = Math.Max(length, 0);
        }
    }

    public void Reset() => text.Clear();

    public override string ToString() => text.ToString();
}

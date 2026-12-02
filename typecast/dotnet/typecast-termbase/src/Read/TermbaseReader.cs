#nullable enable
using System;
using System.Collections.Generic;
using Typecast.Binary.Errors;
using Typecast.Core.Imports;
using Typecast.Termbase.Values;
using Typecast.Termbase.Write;
using Typedef.Core.Validation;

namespace Typecast.Termbase.Read;

public sealed class TermbaseReader
{
    private const int First = 0x4000;
    private const int Count = 0x8000;
    private const ushort Continuation = 0x4000;
    private const ushort Payload = 0x3fff;
    private const int PayloadBits = 14;
    private const int UnitBits = 15;
    private const int U64Bits = 64;

    private readonly string buffer;
    private List<int>? path;

    public TermbaseReader(string buffer)
        : this(buffer, 0, buffer.Length) { }

    public TermbaseReader(string buffer, int start, int end)
    {
        this.buffer = buffer;
        Offset = start;
        End = end;
    }

    public ushort Minor { get; set; } = TermbaseWriter.NewestMinor;

    public ushort EnterImportMinor(params ushort[] minors)
    {
        var importerMinor = Minor;
        Minor = new ImportMinorMapping(minors).Resolve(importerMinor);
        return importerMinor;
    }

    public bool Validates { get; set; }

    public int Offset { get; set; }

    public int End { get; set; }

    public string Buffer => buffer;

    public int UnreadLength => End - Offset;

    public TermbaseReader GetRemainder() =>
        new TermbaseReader(buffer, Offset, End) { Minor = Minor, Validates = Validates };

    public void VerifyEnd()
    {
        if (Offset != End)
        {
            throw new DecodeException("trailing input");
        }
    }

    public void Skip(int length)
    {
        if (length < 0 || length > End - Offset)
        {
            throw new DecodeException("unexpected end of input");
        }
        Offset += length;
    }

    public ushort ReadUnit()
    {
        if (Offset >= End)
        {
            throw new DecodeException("unexpected end of input");
        }
        var value = buffer[Offset] - First;
        if ((uint)value >= Count)
        {
            throw new DecodeException("an invalid character");
        }
        Offset++;
        return (ushort)value;
    }

    private byte ReadByte()
    {
        var value = ReadUnit();
        if (value > byte.MaxValue)
        {
            throw new DecodeException("an integer is too large");
        }
        return (byte)value;
    }

    public ushort ReadFlags(ushort mask)
    {
        var flags = ReadUnit();
        if ((flags & ~mask) != 0)
        {
            throw new DecodeException("invalid flags");
        }
        return flags;
    }

    public bool ReadBool()
    {
        var value = ReadUnit();
        if (value > 1)
        {
            throw new DecodeException("an invalid boolean");
        }
        return value == 1;
    }

    public ulong ReadVaruint()
    {
        ulong value = 0;
        var shift = 0;
        while (true)
        {
            var unit = ReadUnit();
            var part = (ulong)(unit & Payload);
            if (shift >= U64Bits || ((part << shift) >> shift) != part)
            {
                throw new DecodeException("an integer is too large");
            }
            value |= part << shift;
            if ((unit & Continuation) == 0)
            {
                return value;
            }
            shift += PayloadBits;
        }
    }

    public long ReadVarint() => DecodeZigzag(ReadVaruint());

    private ulong ReadVaruint(ulong max)
    {
        var value = ReadVaruint();
        if (value > max)
        {
            throw new DecodeException("an integer is too large");
        }
        return value;
    }

    public int ReadLength() => (int)ReadVaruint(int.MaxValue);

    public string ReadString() => TakeText(ReadLength());

    private string TakeText(int length)
    {
        var start = Offset;
        Skip(length);
        VerifyText(start, Offset);
        return buffer.Substring(start, length);
    }

    private void VerifyText(int start, int end)
    {
        for (var index = start; index < end; index++)
        {
            if (char.IsHighSurrogate(buffer[index]))
            {
                if (index + 1 >= end || !char.IsLowSurrogate(buffer[index + 1]))
                {
                    throw new DecodeException("an invalid character");
                }
                index++;
            }
            else if (char.IsLowSurrogate(buffer[index]))
            {
                throw new DecodeException("an invalid character");
            }
        }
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

    public int ReadValidatedLength(long min, long max)
    {
        var length = ReadLength();
        if (Validates)
        {
            FieldValidation.ValidateLength(path, length, min, max);
        }
        return length;
    }

    public string ReadValidatedString(long min, long max, Pattern? pattern)
    {
        if (!Validates)
        {
            return ReadString();
        }
        var length = ReadLength();
        FieldValidation.ValidateLength(path, length, min, max);
        var value = TakeText(length);
        var bytes = TermbaseWriter.Utf8.GetBytes(value);
        FieldValidation.ValidateMatch(path, pattern, bytes);
        return value;
    }

    public byte[] ReadValidatedBytes(long min, long max)
    {
        if (!Validates)
        {
            return ReadBytes();
        }
        var length = ReadLength();
        FieldValidation.ValidateLength(path, length, min, max);
        return TakeBytes(length);
    }

    public long ValidateRange(long value, long min, long max) =>
        Validates ? FieldValidation.ValidateRange(path, value, min, max) : value;

    public ulong ValidateRange(ulong value, ulong min, ulong max) =>
        Validates ? FieldValidation.ValidateRange(path, value, min, max) : value;

    public double ValidateRange(double value, double min, double max) =>
        Validates ? FieldValidation.ValidateRange(path, value, min, max) : value;

    public byte[] ReadBytes() => TakeBytes(ReadLength());

    private byte[] TakeBytes(int length)
    {
        var bytes = new byte[length];
        for (var index = 0; index < length; index++)
        {
            bytes[index] = ReadByte();
        }
        return bytes;
    }

    public int ReadChar()
    {
        var value = ReadVaruint();
        if (value > 0x10ffff || (value >= 0xd800 && value <= 0xdfff))
        {
            throw new DecodeException("an invalid character");
        }
        return (int)value;
    }

    public byte ReadU8() => ReadByte();

    public sbyte ReadI8() => unchecked((sbyte)ReadByte());

    public ushort ReadU16() => (ushort)ReadVaruint(ushort.MaxValue);

    public uint ReadU32() => (uint)ReadVaruint(uint.MaxValue);

    public ulong ReadU64() => ReadVaruint();

    public short ReadI16()
    {
        var value = ReadVarint();
        if (value < short.MinValue || value > short.MaxValue)
        {
            throw new DecodeException("an integer is too large");
        }
        return (short)value;
    }

    public int ReadI32()
    {
        var value = ReadVarint();
        if (value < int.MinValue || value > int.MaxValue)
        {
            throw new DecodeException("an integer is too large");
        }
        return (int)value;
    }

    public long ReadI64() => ReadVarint();

    private static long DecodeZigzag(ulong value) =>
        unchecked((long)(value >> 1) ^ -(long)(value & 1));

    public float ReadF32() => BitConverter.Int32BitsToSingle(unchecked((int)ReadFixed32()));

    public double ReadF64() => BitConverter.Int64BitsToDouble(unchecked((long)ReadFixed64()));

    public uint ReadFixed32() => (uint)ReadBits(32);

    public ulong ReadFixed64() => ReadBits(64);

    private ulong ReadBits(int bits)
    {
        ulong value = 0;
        var shift = 0;
        while (shift < bits)
        {
            var width = Math.Min(UnitBits, bits - shift);
            var unit = ReadUnit();
            if ((unit >> width) != 0)
            {
                throw new DecodeException("an integer is too large");
            }
            value |= (ulong)unit << shift;
            shift += width;
        }
        return value;
    }

    public string TakeAll() => TakeText(End - Offset);
}

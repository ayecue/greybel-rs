using Typecast.Binary.Errors;
using Typecast.Termbase.Read;
using Typecast.Termbase.Write;
using Typedef.Core.Validation;
using static Typecast.Termbase.Tests.Support.TermbaseCodecFixture;

namespace Typecast.Termbase.Tests;

public class TermbaseTest
{
    [Fact]
    public void ShouldReadWhatItWrites()
    {
        var text = Encode(writer =>
        {
            writer.WriteVaruint(16_384);
            writer.WriteString("test");
        });
        var reader = new TermbaseReader(text);

        Assert.Equal((16_384ul, "test"), (reader.ReadVaruint(), reader.ReadString()));
        reader.VerifyEnd();
    }

    [Fact]
    public void ShouldWriteValuesBelow16384AsOneCharacter()
    {
        Assert.Equal("\u4000", Encode(writer => writer.WriteU32(0)));
        Assert.Equal("\u7fff", Encode(writer => writer.WriteU32(16_383)));
        Assert.Equal(CreateText(320), Encode(writer => writer.WriteU16(320)));
    }

    [Fact]
    public void ShouldContinueLargerValuesIn14BitGroupsLowFirst()
    {
        Assert.Equal(CreateText(0x4000, 1), Encode(writer => writer.WriteU32(16_384)));
        Assert.Equal(5, Encode(writer => writer.WriteU64(ulong.MaxValue)).Length);
        Assert.Equal(
            ulong.MaxValue,
            Decode(reader => reader.ReadU64(), Encode(writer => writer.WriteU64(ulong.MaxValue)))
        );
    }

    [Fact]
    public void ShouldZigzagSignedIntegers()
    {
        var values = new[] { -1, 1, -8192, 8191 };
        var expectation = new[]
        {
            CreateText(1),
            CreateText(2),
            CreateText(16_383),
            CreateText(16_382),
        };

        var texts = values.Select(value => Encode(writer => writer.WriteI32(value))).ToArray();

        Assert.Equal(expectation, texts);
    }

    [Fact]
    public void ShouldRetainTheTextOfAStringAfterItsUtf16Length()
    {
        const string value = "a;b\u001b\u0007\U0001F600";
        var text = Encode(writer => writer.WriteString(value));

        Assert.Equal(CreateText(7) + value, text);
        Assert.Equal(value, Decode(reader => reader.ReadString(), text));
    }

    [Fact]
    public void ShouldWriteFloatsAsTheirBitsIn15BitUnits()
    {
        Assert.Equal(3, Encode(writer => writer.WriteF32(1.5f)).Length);
        Assert.Equal(5, Encode(writer => writer.WriteF64(-0.1)).Length);
        Assert.Equal(
            1.5f,
            Decode(reader => reader.ReadF32(), Encode(writer => writer.WriteF32(1.5f)))
        );
        Assert.Equal(
            -0.1,
            Decode(reader => reader.ReadF64(), Encode(writer => writer.WriteF64(-0.1)))
        );
    }

    [Fact]
    public void ShouldWriteListsAndOptionsAsTheBinaryCodecDoes()
    {
        var text = Encode(writer =>
        {
            writer.WriteLength(3);
            writer.WriteU16(3);
            writer.WriteU16(255);
            writer.WriteU16(4095);
        });

        Assert.Equal(CreateText(3, 3, 255, 4095), text);
        Assert.Equal(
            CreateText(1, 1),
            Encode(writer =>
            {
                writer.WriteBool(true);
                writer.WriteBool(true);
            })
        );
        Assert.Equal(CreateText(0), Encode(writer => writer.WriteBool(false)));
    }

    [Fact]
    public void ShouldWrite15FlagBitsInEachUnit()
    {
        var text = Encode(writer =>
        {
            writer.WriteFlags(0x7fff);
            writer.WriteFlags(0b11);
        });
        var reader = new TermbaseReader(text);

        Assert.Equal(CreateText(0x7fff, 0b11), text);
        Assert.Equal((ushort)0x7fff, reader.ReadFlags(0x7fff));
        Assert.Throws<DecodeException>(() => reader.ReadFlags(0b1));
    }

    [Fact]
    public void ShouldRejectCharactersOutsideTheUnits()
    {
        Assert.Throws<DecodeException>(() => Decode(reader => reader.ReadU32(), "7"));
        Assert.Throws<DecodeException>(() => Decode(reader => reader.ReadU32(), "\uC000"));
    }

    [Fact]
    public void ShouldRejectTrailingInput()
    {
        var reader = new TermbaseReader(CreateText(1, 2));

        reader.ReadU8();

        Assert.Throws<DecodeException>(reader.VerifyEnd);
    }

    [Fact]
    public void ShouldRejectAShortStringAndAVaruintBeyond64Bits()
    {
        Assert.Throws<DecodeException>(() =>
            Decode(reader => reader.ReadString(), CreateText(3) + "ab")
        );
        Assert.Throws<DecodeException>(() =>
            Decode(
                reader => reader.ReadU64(),
                CreateText(0x7fff, 0x7fff, 0x7fff, 0x7fff, 0x7fff, 1)
            )
        );
    }

    [Fact]
    public void ShouldRejectAStringLengthThatSplitsASurrogatePair()
    {
        var text = CreateText(1) + "\U0001F600";

        Assert.Throws<DecodeException>(() => Decode(reader => reader.ReadString(), text));
    }

    [Fact]
    public void ShouldReportTheRequirementAStringViolates()
    {
        var text = Encode(writer => writer.WriteString("long"));
        var reader = new TermbaseReader(text) { Validates = true };

        var error = Assert.Throws<ValidationException>(() =>
            reader.ReadValidatedString(0, 2, null)
        );

        Assert.Equal(Requirement.MaxLength, error.Requirement);
    }
}

using Typecast.Binary.Errors;
using Typecast.Termbase.Read;
using static Typecast.Termbase.Tests.Support.TermbaseCodecFixture;

namespace Typecast.Termbase.Tests;

public class TermbaseTest
{
    [Fact]
    public void ShouldWriteIntegersAsDecimalNumbers()
    {
        var text = Encode(writer =>
        {
            writer.WriteU32(16_384);
            writer.WriteI64(long.MinValue);
            writer.WriteBool(true);
            writer.WriteU64(ulong.MaxValue);
        });

        Assert.Equal("16384,-9223372036854775808,1,18446744073709551615|", text);
        Assert.Equal(
            (16_384u, long.MinValue, true, ulong.MaxValue),
            Decode(
                reader => (reader.ReadU32(), reader.ReadI64(), reader.ReadBool(), reader.ReadU64()),
                text
            )
        );
    }

    [Fact]
    public void ShouldRetainTheTextOfAStringAfterItsUtf16Length()
    {
        const string value = "a;b,|\u001b\u0007\U0001F600";
        var text = Encode(writer => writer.WriteString(value));

        Assert.Equal("9|" + value, text);
        Assert.Equal(value, Decode(reader => reader.ReadString(), text));
    }

    [Fact]
    public void ShouldWriteUnitListsAsTheirUnitCountAndUnits()
    {
        var text = Encode(writer => writer.WriteUnits(new ushort[] { 3, 255, 16_383, 16_384 }));

        Assert.Equal("5|" + CreateText(3, 255, 16_383, 0x4000, 1), text);
        Assert.Equal(
            new ushort[] { 3, 255, 16_383, 16_384 },
            Decode(reader => reader.ReadUnitsU16(), text)
        );
    }

    [Fact]
    public void ShouldReadBytesPacked15BitsPerUnitLowBitsFirst()
    {
        var reader = new TermbaseReader("", CreateText(0x1ff, 0));

        Assert.Equal(new byte[] { 0xff, 0x01 }, reader.ReadPackedBytes(2));
        reader.VerifyEnd();
        Assert.Throws<DecodeException>(() =>
            new TermbaseReader("", CreateText(1)).ReadPackedBytes(2)
        );
    }

    [Theory]
    [InlineData("1,256|", "[0] is 256, outside 0 to 255")]
    [InlineData("1,0.5|", "[0] is 0.5, not an integer")]
    [InlineData("1,1e3|", "[0] is \"1e3\", not a number")]
    [InlineData("1,[1|", "[0] is \"[1\", not a number")]
    [InlineData("1, 1|", "[0] is \" 1\", not a number")]
    [InlineData("1,,|", "[0] is \"\", not a number")]
    [InlineData("2,1|", "[1] is missing")]
    [InlineData("1,1,1|", "the numbers continue after the last value")]
    public void ShouldRejectValuesOutsideTheGrammarOrTheType(string text, string message)
    {
        var error = Assert.Throws<FieldException>(() =>
            Decode(
                reader =>
                {
                    var count = reader.ReadLength();
                    for (var index = 0; index < count; index++)
                    {
                        reader.EnterItem(index);
                        reader.ReadU8();
                        reader.Exit();
                    }
                    return count;
                },
                text
            )
        );

        Assert.Equal(message, error.Message);
    }

    [Fact]
    public void ShouldRejectAStringPastTheStringsOrSplittingACharacter()
    {
        Assert.Equal(
            "the next value is 3 characters long, past the end of the strings",
            Assert
                .Throws<FieldException>(() => Decode(reader => reader.ReadString(), "3|ab"))
                .Message
        );
        Assert.Equal(
            "the next value is 1 characters long, which splits a character",
            Assert
                .Throws<FieldException>(() => Decode(reader => reader.ReadString(), "1|\U0001F600"))
                .Message
        );
    }
}

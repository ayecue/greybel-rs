using Typecast.Binary.Read;
using Typecast.Binary.Tests.FillSchema;
using Typecast.Binary.Write;
using FillTask = Typecast.Binary.Tests.FillSchema.Task;

namespace Typecast.Binary.Tests;

public class FillTest
{
    [Fact]
    public void ShouldFillFieldsAnOlderMinorDidNotWrite()
    {
        var value = new FillTask("root", Level.High, "ignored", 9, 9);
        var writer = new BinaryWriter { Minor = 0 };

        TaskCodec.Write(writer, value);

        var reader = new BinaryReader(writer.ToArray()) { Minor = 0 };
        var result = TaskCodec.Read(reader);

        Assert.Equal("root", result.Owner);
        Assert.Equal(2, result.Priority);
        Assert.Equal(3, result.Retries);
        reader.VerifyEnd();
    }
}

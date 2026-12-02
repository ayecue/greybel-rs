using Typecast.Termbase.Read;
using Typecast.Termbase.Tests.FillSchema;
using Typecast.Termbase.Write;
using FillTask = Typecast.Termbase.Tests.FillSchema.Task;

namespace Typecast.Termbase.Tests;

public class FillTest
{
    [Fact]
    public void ShouldFillFieldsAnOlderMinorDidNotWrite()
    {
        var value = new FillTask("root", Level.High, "ignored", 9, 9);
        var writer = new TermbaseWriter { Minor = 0 };

        value.Write(writer);

        var reader = new TermbaseReader(writer.ToString()) { Minor = 0 };
        var result = FillTask.Read(reader);

        Assert.Equal("root", result.Owner);
        Assert.Equal(2, result.Priority);
        Assert.Equal(3, result.Retries);
        reader.VerifyEnd();
    }
}

using Typecast.Json.Read;
using Typecast.Json.Tests.FillSchema;
using FillTask = Typecast.Json.Tests.FillSchema.Task;

namespace Typecast.Json.Tests;

public class FillTest
{
    [Fact]
    public void ShouldFillMandatoryFieldsAbsentFromJson()
    {
        var result = FillTask.ReadJson(
            JsonReader.Parse("{\"client\":\"root\",\"level\":\"High\"}")
        );

        Assert.Equal("root", result.Client);
        Assert.Equal(Level.High, result.Level);
        Assert.Equal("root", result.Owner);
        Assert.Equal(2, result.Priority);
        Assert.Equal(3, result.Retries);
    }
}

using System.IO;
using Typecast.Termbase.Tests.FillSchema;
using static Typecast.Termbase.Tests.Support.TermbaseCodecFixture;
using FillTask = Typecast.Termbase.Tests.FillSchema.Task;

namespace Typecast.Termbase.Tests;

public class ConformanceTest
{
    [Fact]
    public void ShouldReadTheRustFixtureAndWriteTheIdenticalText()
    {
        var path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "Task.termbase");
        var text = File.ReadAllText(path);

        var value = Decode(FillTask.Read, text);

        Assert.Equal(
            ("root", Level.High, "guest", (byte)9, (byte)2),
            (value.Client, value.Level, value.Owner, value.Priority, value.Retries)
        );
        Assert.Equal(text, Encode(value.Write));
    }
}

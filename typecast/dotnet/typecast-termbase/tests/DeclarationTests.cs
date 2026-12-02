using Typecast.Termbase.Tests.Declarations;
using static Typecast.Termbase.Tests.Support.TermbaseCodecFixture;

namespace Typecast.Termbase.Tests;

public class DeclarationTest
{
    [Fact]
    public void ShouldReadAStructBackAsItWasWritten()
    {
        var settings = new Settings(
            level: Level.Warning,
            signal: Signal.Hang,
            levels: new Dictionary<Level, Signal>
            {
                [Level.Info] = Signal.Hang,
                [Level.Error] = Signal.Kill,
            },
            aliases: new Dictionary<string, IReadOnlyList<string>> { ["ls"] = ["dir"] },
            lineLimits: new LineLimits(textPerLine: 80, tagsPerLine: 12),
            ratio: -0.25
        );
        var text = Encode(settings.Write);

        var read = Decode(Settings.Read, text);

        Assert.Equal(text, Encode(read.Write));
        Assert.Equal(
            (Level.Warning, Signal.Hang, 80u, (uint?)12, -0.25),
            (
                read.Level,
                read.Signal,
                read.LineLimits!.TextPerLine,
                read.LineLimits.TagsPerLine,
                read.Ratio
            )
        );
        Assert.Equal(["dir"], read.Aliases!["ls"]);
    }

    [Fact]
    public void ShouldWriteTheFieldsAStructExtendsBeforeItsOwn()
    {
        var program = new ScheduledProgram("backup", ["-q"], "guest", 300);

        var text = Encode(program.Write);

        Assert.Equal(
            CreateText(6)
                + "backup"
                + CreateText(1, 2)
                + "-q"
                + CreateText(5)
                + "guest"
                + CreateText(300),
            text
        );
        Assert.Equal(text, Encode(Decode(ScheduledProgram.Read, text).Write));
    }

    [Fact]
    public void ShouldReadEachVariantOfAUnionBack()
    {
        Output[] outputs =
        [
            new Output.Text("done"),
            new Output.File("/var/log", append: true),
            new Output.Nothing(),
        ];

        var read = outputs.Select(output => Decode(Output.Read, Encode(output.Write))).ToArray();

        Assert.Equal(
            outputs.Select(output => output.GetType()),
            read.Select(output => output.GetType())
        );
        Assert.Equal(
            outputs.Select(output => Encode(output.Write)),
            read.Select(output => Encode(output.Write))
        );
    }
}

using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class CommandLineTest
{
    [Fact]
    public void ShouldDecodeSharedBatches()
    {
        foreach (JObject fixture in ReadFixture()["batches"]!.Cast<JObject>())
        {
            string line = fixture.Value<string>("line")!;
            List<CommandLine.Result> results = CommandLine.ReadCommands(line)!;
            JArray fixtureCommands = (JArray)fixture["commands"]!;

            Assert.True(CommandLine.IsLine(line));
            Assert.Equal(fixtureCommands.Count, results.Count);
            for (int index = 0; index < results.Count; index++)
            {
                Assert.Null(results[index].Error);
                Assert.True(
                    JToken.DeepEquals(
                        fixtureCommands[index],
                        CommandJson.Write(results[index].Command!)
                    ),
                    $"{fixture.Value<string>("name")}: command {index}"
                );
            }
            Assert.Equal(
                line,
                CommandLine.WriteCommands(results.Select(result => result.Command!).ToArray())
            );
        }
    }

    [Fact]
    public void ShouldWriteSharedResponses()
    {
        foreach (JObject fixture in ReadFixture()["responses"]!.Cast<JObject>())
        {
            Response response = CommandJson.ReadResponse(fixture["response"]!);

            Assert.Equal(fixture.Value<string>("line"), CommandLine.WriteResponse(response));
            Assert.True(
                JToken.DeepEquals(
                    fixture["response"],
                    CommandJson.WriteResponse(
                        CommandLine.ReadResponse(fixture.Value<string>("line")!)!
                    )
                )
            );
        }
    }

    [Fact]
    public void ShouldReadInvalidLinesUpToTheirFailures()
    {
        foreach (JObject fixture in ReadFixture()["invalid_lines"]!.Cast<JObject>())
        {
            string? body = fixture.Value<string>("text");
            if (body == null)
            {
                body = string.Concat(
                    fixture["units"]!
                        .Values<uint>()
                        .Select(unit => ((char)(0x4000 + unit)).ToString())
                );
            }
            string line = CommandLine.Prefix + body + CommandLine.Suffix;
            List<CommandLine.Result> results = CommandLine.ReadCommands(line)!;
            int count = fixture.Value<int>("commands");

            Assert.Equal(count + 1, results.Count);
            Assert.Equal(count, results.Count(result => result.Command != null));
            Assert.Null(results[^1].Command);
            Assert.NotNull(results[^1].Error);
            Assert.Equal(fixture.Value<string>("error"), results[^1].Error!.Message);
        }
    }

    [Fact]
    public void ShouldRetainLinesWithoutTheFramingAsText()
    {
        foreach (string line in ReadFixture()["not_lines"]!.Values<string>()!)
        {
            Assert.False(CommandLine.IsLine(line));
            Assert.Null(CommandLine.ReadCommands(line));
            Assert.Null(CommandLine.ReadResponse(line));
        }
    }

    [Fact]
    public void ShouldSplitUpdatesAtEveryCommandAndShowFailures()
    {
        string present = CommandLine.WriteCommands(new Command[] { new Command.Present(1) });
        string unknown = CommandLine.Prefix + "\u4000\u4001\u4063" + CommandLine.Suffix;

        TerminalOutput output = TerminalOutput.Split(
            "a\nb\n" + present + "\n" + unknown + "\nc",
            true
        );

        Assert.True(output.HasCommandLines);
        Assert.Equal(present.Length + unknown.Length, output.CommandCharacterCount);
        Assert.Equal(1, output.PresentCount);
        Assert.Equal(4, output.Segments.Count);
        Assert.Equal("a\nb", output.Segments[0].Text);
        Assert.IsType<Command.Present>(output.Segments[1].Command);
        Assert.Equal(0, output.Segments[1].Index);
        Assert.Contains(
            "terminal extension: command 0: the line isn't valid termbase text:",
            output.Segments[2].Text
        );
        Assert.Equal("c", output.Segments[3].Text);
        Assert.False(TerminalOutput.Split("plain", false).HasCommandLines);
    }

    [Fact]
    public void ShouldRetainEmptyLinesAroundCommandLines()
    {
        string present = CommandLine.WriteCommands(new Command[] { new Command.Present(1) });
        TerminalOutput output = TerminalOutput.Split("\n" + present + "\n", false);

        Assert.Equal(3, output.Segments.Count);
        Assert.Equal(0, output.CommandCharacterCount);
        Assert.Equal(0, output.PresentCount);
        Assert.Equal("", output.Segments[0].Text);
        Assert.Equal("", output.Segments[2].Text);
    }

    [Fact]
    public void ShouldDescribeMinorAndCommandFailures()
    {
        string future = CommandLine.Prefix + "\u4001\u4000" + CommandLine.Suffix;
        List<CommandLine.Result> results = CommandLine.ReadCommands(future)!;

        Assert.Equal(
            "terminal extension: command 0: the line is written with terminal-extension 1.1; this terminal reads up to 1.0",
            CommandLine.DescribeFailure(0, null, results[0].Error!)
        );
        Assert.Equal(
            "terminal extension: command 12 (blit): there is no canvas 3",
            CommandLine.DescribeFailure(
                12,
                new Command.Blit(3, 1, new Area(0, 0, 1, 1), new Area(0, 0, 1, 1), 255),
                new TerminalCommandException("there is no canvas 3")
            )
        );
    }

    private static JObject ReadFixture()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "commands.json");
        return JObject.Parse(File.ReadAllText(path));
    }
}

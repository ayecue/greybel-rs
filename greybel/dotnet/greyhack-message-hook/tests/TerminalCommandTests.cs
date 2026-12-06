using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class CommandBatchTest
{
    [Fact]
    public void ShouldDecodeSharedBatches()
    {
        foreach (JObject fixture in ReadFixture()["batches"]!.Cast<JObject>())
        {
            string line = fixture.Value<string>("line")!;
            List<CommandBatch.Result> results = CommandBatch.ReadCommands(line)!;
            JArray fixtureCommands = (JArray)fixture["commands"]!;

            Assert.True(CommandBatch.IsLine(line));
            Assert.Equal(fixtureCommands.Count, results.Count);
            for (int index = 0; index < results.Count; index++)
            {
                Assert.Null(results[index].Error);
                Assert.True(
                    CommandJson.AreEqual(
                        fixtureCommands[index],
                        CommandJson.Write(results[index].Command!)
                    ),
                    $"{fixture.Value<string>("name")}: command {index}"
                );
            }
            if (fixture["compression"] == null)
            {
                Assert.Equal(
                    line,
                    CommandBatch.WriteCommands(results.Select(result => result.Command!).ToArray())
                );
            }
        }
    }

    [Fact]
    public void ShouldReadValidLines()
    {
        foreach (JObject fixture in ReadFixture()["valid_lines"]!.Cast<JObject>())
        {
            List<CommandBatch.Result> results = CommandBatch.ReadCommands(CreateLine(fixture))!;
            JArray fixtureCommands = (JArray)fixture["commands"]!;

            Assert.Equal(fixtureCommands.Count, results.Count);
            for (int index = 0; index < results.Count; index++)
            {
                Assert.Null(results[index].Error);
                Assert.True(
                    CommandJson.AreEqual(
                        fixtureCommands[index],
                        CommandJson.Write(results[index].Command!)
                    ),
                    $"{fixture.Value<string>("name")}: command {index}"
                );
            }
        }
    }

    [Fact]
    public void ShouldWriteSharedResponses()
    {
        foreach (JObject fixture in ReadFixture()["responses"]!.Cast<JObject>())
        {
            Response response = CommandJson.ReadResponse(fixture["response"]!);

            Assert.Equal(fixture.Value<string>("line"), CommandBatch.WriteResponse(response));
            Assert.True(
                JToken.DeepEquals(
                    fixture["response"],
                    CommandJson.WriteResponse(
                        CommandBatch.ReadResponse(fixture.Value<string>("line")!)!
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
            List<CommandBatch.Result> results = CommandBatch.ReadCommands(CreateLine(fixture))!;
            int count = fixture.Value<int>("commands");

            Assert.Equal(count + 1, results.Count);
            Assert.Equal(count, results.Count(result => result.Command != null));
            Assert.Null(results[^1].Command);
            Assert.NotNull(results[^1].Error);
            Assert.Equal(
                fixture.Value<string>("error"),
                CommandBatch.DescribeFailure(count, null, results[^1].Error!)
            );
        }
    }

    [Fact]
    public void ShouldConvertTheSharedKeyTextsBothWays()
    {
        foreach (JObject fixture in ReadFixture()["keys"]!.Cast<JObject>())
        {
            string text = fixture.Value<string>("text")!;
            ushort code = fixture.Value<ushort>("code");

            Assert.Equal(code, TerminalKey.Parse(text));
            Assert.Equal(text, TerminalKey.ToText(code));
        }
        foreach (string text in ReadFixture()["unknown_keys"]!.Values<string>()!)
        {
            Assert.Null(TerminalKey.Parse(text));
        }
        Assert.Null(TerminalKey.ToText(29));
        Assert.Null(TerminalKey.ToText(0x85));
    }

    [Fact]
    public void ShouldGiveEveryCommandTheVariantIndexItsLineCarries()
    {
        JObject batch = ReadFixture()["batches"]!.Cast<JObject>().First();
        foreach (
            CommandBatch.Result result in CommandBatch.ReadCommands(batch.Value<string>("line")!)!
        )
        {
            string line = CommandBatch.WriteCommands(new[] { result.Command! });
            string index = line.Split('|', ',')[3];

            Assert.Equal(index, CommandBatch.GetIndex(result.Command!).ToString());
            Assert.Equal(
                CommandBatch.GetName(result.Command!),
                CommandBatch.FindName(uint.Parse(index))
            );
        }
    }

    [Fact]
    public void ShouldRetainLinesWithoutTheFramingAsText()
    {
        foreach (string line in ReadFixture()["not_lines"]!.Values<string>()!)
        {
            Assert.False(CommandBatch.IsLine(line));
            Assert.Null(CommandBatch.ReadCommands(line));
            Assert.Null(CommandBatch.ReadResponse(line));
        }
    }

    [Fact]
    public void ShouldSplitUpdatesAtEveryCommandAndShowFailures()
    {
        string show = CommandBatch.WriteCommands(new Command[] { new Command.Show() });
        string unknown = CommandBatch.Prefix + "0,0,1|99|" + CommandBatch.Suffix;

        TerminalOutput output = TerminalOutput.Split(
            "a\nb\n" + show + "\n" + unknown + "\nc",
            true
        );

        Assert.True(output.HasCommandLines);
        Assert.Equal(show.Length + unknown.Length, output.CommandCharacterCount);
        Assert.Equal(1, output.ShowCount);
        Assert.Equal(4, output.Segments.Count);
        Assert.Equal("a\nb", output.Segments[0].Text);
        Assert.IsType<Command.Show>(output.Segments[1].Command);
        Assert.Equal(0, output.Segments[1].Index);
        Assert.Contains(
            "terminal extension: command 0: the line isn't valid termbase text: no variant 99",
            output.Segments[2].Text
        );
        Assert.Equal("c", output.Segments[3].Text);
        Assert.False(TerminalOutput.Split("plain", false).HasCommandLines);
    }

    [Fact]
    public void ShouldRetainEmptyLinesAroundCommandLines()
    {
        string show = CommandBatch.WriteCommands(new Command[] { new Command.Show() });
        TerminalOutput output = TerminalOutput.Split("\n" + show + "\n", false);

        Assert.Equal(3, output.Segments.Count);
        Assert.Equal(0, output.CommandCharacterCount);
        Assert.Equal(0, output.ShowCount);
        Assert.Equal("", output.Segments[0].Text);
        Assert.Equal("", output.Segments[2].Text);
    }

    [Fact]
    public void ShouldDescribeMinorAndCommandFailures()
    {
        string future = CommandBatch.Prefix + "1,0,0||" + CommandBatch.Suffix;
        List<CommandBatch.Result> results = CommandBatch.ReadCommands(future)!;

        Assert.Equal(
            "terminal extension: command 0: the line is written with terminal-extension 1.1; this terminal reads up to 1.0",
            CommandBatch.DescribeFailure(0, null, results[0].Error!)
        );
        Assert.Equal(
            "terminal extension: command 12 (blit): there is no image 3",
            CommandBatch.DescribeFailure(
                12,
                new Command.Blit(3, 1, new Area(0, 0, 1, 1), new Area(0, 0, 1, 1), 255),
                new TerminalCommandException("there is no image 3")
            )
        );
    }

    /// <summary>The line of a fixture's <c>body</c>, with its <c>packed</c> bytes appended 15 bits per unit.</summary>
    private static string CreateLine(JObject fixture)
    {
        var buffer = new System.Text.StringBuilder();
        int bits = 0;
        int length = 0;
        foreach (byte value in fixture["packed"]?.Values<byte>() ?? Enumerable.Empty<byte>())
        {
            bits |= value << length;
            length += 8;
            if (length >= 15)
            {
                buffer.Append((char)(0x4000 + (bits & 0x7fff)));
                bits >>= 15;
                length -= 15;
            }
        }
        if (length > 0)
        {
            buffer.Append((char)(0x4000 + bits));
        }
        return CommandBatch.Prefix + fixture.Value<string>("body") + buffer + CommandBatch.Suffix;
    }

    private static JObject ReadFixture()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "commands.json");
        return JObject.Parse(File.ReadAllText(path));
    }
}

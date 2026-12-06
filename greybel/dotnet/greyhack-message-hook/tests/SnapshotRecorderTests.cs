using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class SnapshotRecorderTests
{
    /// <summary>Each push step's <c>result</c> is the snapshot it took, as in the Rust test of the same fixture.</summary>
    [Fact]
    public void ShouldRunTheSharedSnapshotCases()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "snapshots.json");

        foreach (JObject fixture in JArray.Parse(File.ReadAllText(path)).Cast<JObject>())
        {
            var recorder = new SnapshotRecorder();
            var state = new TerminalState(640, 360, 640, 360, DockSide.Top, 0);
            var results = new JArray();
            var fixtureResults = new JArray();

            foreach (JObject step in fixture["steps"]!.Cast<JObject>())
            {
                fixtureResults.Add(step["result"] ?? JValue.CreateNull());
                uint time = step.Value<uint?>("time") ?? 0;
                JToken result = JValue.CreateNull();
                switch (step.Value<string>("action"))
                {
                    case "press":
                        recorder.RecordPress(ReadKey(step), time);
                        break;
                    case "release":
                        recorder.RecordRelease(ReadKey(step));
                        break;
                    case "release_all":
                        recorder.ClearActiveKeys();
                        break;
                    case "failure":
                        for (int index = 0; index < (step.Value<int?>("count") ?? 1); index++)
                        {
                            recorder.RecordFailure(step.Value<uint>("kind"), time);
                        }
                        break;
                    case "transaction":
                        recorder.RecordTransaction(
                            new TransactionResult(
                                step.Value<uint>("transaction"),
                                TransactionStatus.Success,
                                0,
                                new List<Failure>()
                            ),
                            time
                        );
                        break;
                    case "truncation":
                        recorder.RecordTruncation();
                        break;
                    case "prompt":
                        recorder.ShowPrompt();
                        break;
                    case "response":
                        recorder.FinishPrompt();
                        break;
                    case "state":
                        uint width = step.Value<uint>("width");
                        uint height = step.Value<uint>("height");
                        state = new TerminalState(
                            width,
                            height,
                            width,
                            height,
                            DockSide.Top,
                            step.Value<uint>("memory")
                        );
                        break;
                    case "push":
                        Response.Snapshot snapshot = recorder.TakePush(state, time);
                        result = snapshot == null ? JValue.CreateNull() : Describe(snapshot);
                        break;
                }
                results.Add(result);
            }

            string name = fixture.Value<string>("name")!;
            Assert.True(JToken.DeepEquals(fixtureResults, results), $"{name}: {results}");
        }
    }

    [Fact]
    public void ShouldRemoveTheLinesInWhichBashRejectedAResponse()
    {
        string snapshot = CommandBatch.WriteResponse(
            new SnapshotRecorder().CreateSnapshot(
                new TerminalState(640, 360, 640, 360, DockSide.Top, 0),
                0
            )
        );
        string size = CommandBatch.WriteResponse(new Response.Size(1, 2, 3));

        Assert.Equal(
            "before\nafter",
            ResponseRejectionFilter.Remove("before\n" + snapshot + ": command not found\nafter")
        );
        Assert.Equal("", ResponseRejectionFilter.Remove(snapshot + ": command not found"));
        Assert.Equal("", ResponseRejectionFilter.Remove(size + ": command not found"));
        Assert.Null(
            ResponseRejectionFilter.Remove(
                CommandBatch.WriteCommands(new List<Command> { new Command.Show() })
                    + ": command not found"
            )
        );
        Assert.Null(ResponseRejectionFilter.Remove(snapshot));
        Assert.Null(ResponseRejectionFilter.Remove("plain text"));
    }

    private static ushort ReadKey(JObject step)
    {
        return TerminalKey.Parse(step.Value<string>("key")!)!.Value;
    }

    private static JObject Describe(Response.Snapshot snapshot)
    {
        return new JObject
        {
            ["time"] = snapshot.Time,
            ["width"] = snapshot.Width,
            ["height"] = snapshot.Height,
            ["memory"] = snapshot.Memory,
            ["active_keys"] = new JArray(
                snapshot.ActiveKeys.Select(key => TerminalKey.ToText(key))
            ),
            ["presses"] = new JArray(
                snapshot.KeyHistory.Presses.Select(press => new JArray(
                    press.Id,
                    TerminalKey.ToText(press.Key)!,
                    press.Time
                ))
            ),
            ["is_press_history_truncated"] = snapshot.KeyHistory.IsTruncated,
            ["failures"] = new JArray(
                snapshot.Failures.Failures.Select(failure => new JArray(failure.Id, failure.Kind))
            ),
            ["is_failure_history_truncated"] = snapshot.Failures.IsTruncated,
            ["transactions"] = new JArray(
                snapshot.Transactions.Results.Select(result => result.Transaction)
            ),
            ["truncation_count"] = snapshot.TruncationCount,
        };
    }
}

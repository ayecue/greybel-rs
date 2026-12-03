using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests;

public class KeyCaptureTests
{
    [Fact]
    public void ShouldRepeatUnacknowledgedPressesAndAdvanceOffsets()
    {
        var capture = new KeyCapture();
        capture.SetActive(true);
        capture.RequestSnapshot(0, 0);
        capture.RecordKey("a");

        Response.Snapshot first = capture.CreateSnapshot(GetState());

        capture.RequestSnapshot(0, 0);
        Assert.Null(capture.CreateSnapshot(GetState()));
        capture.RecordKey("b");
        Response.Snapshot second = capture.CreateSnapshot(GetState());

        capture.RequestSnapshot(0, 1);
        capture.RecordKey("c");
        Response.Snapshot third = capture.CreateSnapshot(GetState());

        Assert.NotNull(first);
        Assert.Equal(1u, first.Number);
        Assert.Equal(new[] { "a" }, first.Presses);
        Assert.Equal(0u, first.PressOffset);
        Assert.Equal(new[] { "a" }, first.PressedKeys);
        Assert.NotNull(second);
        Assert.Equal(2u, second.Number);
        Assert.Equal(new[] { "a", "b" }, second.Presses);
        Assert.Equal(0u, second.PressOffset);
        Assert.NotNull(third);
        Assert.Equal(new[] { "b", "c" }, third.Presses);
        Assert.Equal(1u, third.PressOffset);
        Assert.Equal(new[] { "c" }, third.PressedKeys);
    }

    [Fact]
    public void ShouldClampAcknowledgementToTheNewestSnapshot()
    {
        var capture = new KeyCapture();
        capture.SetActive(true);
        capture.RequestSnapshot(0, uint.MaxValue);
        capture.RecordKey("a");
        Response.Snapshot first = capture.CreateSnapshot(GetState());

        capture.RequestSnapshot(0, uint.MaxValue);
        capture.RecordKey("b");
        Response.Snapshot second = capture.CreateSnapshot(GetState());

        Assert.NotNull(first);
        Assert.NotNull(second);
        Assert.Equal(new[] { "b" }, second.Presses);
        Assert.Equal(1u, second.PressOffset);
    }

    [Fact]
    public void ShouldRequireARequestAndClearRecordsOnDeactivation()
    {
        var capture = new KeyCapture();
        capture.SetActive(true);
        capture.RecordKey("a");
        Assert.Null(capture.CreateSnapshot(GetState()));

        capture.RequestSnapshot(0, 0);
        Assert.NotNull(capture.CreateSnapshot(GetState()));
        capture.RecordKey("b");
        capture.RequestSnapshot(0, 0);
        capture.SetActive(false);

        Assert.False(capture.RecordKey("c"));
        Assert.Null(capture.CreateSnapshot(GetState()));

        capture.SetActive(true);
        capture.RequestSnapshot(0, 0);
        capture.RecordKey("d");
        Response.Snapshot snapshot = capture.CreateSnapshot(GetState());

        Assert.NotNull(snapshot);
        Assert.Equal(new[] { "d" }, snapshot.Presses);
        Assert.Equal(2u, snapshot.PressOffset);
    }

    [Fact]
    public void ShouldAcknowledgeFailuresAndTruncation()
    {
        var capture = new KeyCapture();
        capture.SetActive(true);
        capture.RecordFailure("present", "terminal extension: command 0 (present): no canvas");
        capture.RecordTruncation();
        capture.RequestSnapshot(3, 0);

        Response.Snapshot first = capture.CreateSnapshot(GetState());

        capture.RequestSnapshot(4, first.Number);
        capture.RecordKey("x");
        Response.Snapshot second = capture.CreateSnapshot(GetState());

        Assert.Equal(3u, first.Request);
        Failure failure = Assert.Single(first.Failures);
        Assert.Equal("present", failure.Kind);
        Assert.Equal("terminal extension: command 0 (present): no canvas", failure.Message);
        Assert.True(first.IsOutputTruncated);
        Assert.Equal(4u, second.Request);
        Assert.Empty(second.Failures);
        Assert.Equal(1u, second.FailureOffset);
        Assert.False(second.IsOutputTruncated);
    }

    [Fact]
    public void ShouldLimitRecordsAndDetectStateChanges()
    {
        var capture = new KeyCapture();
        capture.SetActive(true);
        for (int index = 0; index < 70; index++)
        {
            capture.RecordKey(index.ToString());
            capture.RecordKey("");
            capture.RecordFailure("fill", index.ToString());
        }
        capture.RequestSnapshot(0, 0);

        Response.Snapshot first = capture.CreateSnapshot(GetState());
        capture.RequestSnapshot(0, 0);
        Response.Snapshot same = capture.CreateSnapshot(GetState());
        capture.RequestSnapshot(0, 0);
        Response.Snapshot resizeSnapshot = capture.CreateSnapshot(GetState(100, 80));

        Assert.Equal(64, first.Presses.Count);
        Assert.Equal(16, first.Failures.Count);
        Assert.Null(same);
        Assert.NotNull(resizeSnapshot);
        Assert.Equal(100u, resizeSnapshot.Width);
        Assert.Equal(80u, resizeSnapshot.Height);
    }

    private static TerminalState GetState(uint width = 640, uint height = 360)
    {
        return new TerminalState(width, height, width, height, DockSide.Top, 0);
    }
}

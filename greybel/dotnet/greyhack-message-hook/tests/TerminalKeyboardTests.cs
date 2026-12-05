using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests;

public class TerminalKeyboardTests
{
    private const int KeyW = 119;
    private const int LeftArrow = 276;

    [Fact]
    public void ShouldPressEveryKeyDownUntilItsKeyUp()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadKeyDown(KeyW, null, 0);
        keyboard.ReadKeyDown(0, "w", 0);
        keyboard.ReadKeyDown(LeftArrow, "LeftArrow", 5);
        keyboard.ReadKeyDown(KeyW, "w", 40);
        Response.Snapshot both = TakeSnapshot(recorder, 50);

        keyboard.ReadKeyUp(LeftArrow);
        Response.Snapshot one = TakeSnapshot(recorder, 60);

        Assert.Equal(new[] { "w", "LeftArrow" }, ReadTexts(both.ActiveKeys));
        Assert.Equal(
            new[] { "w", "LeftArrow" },
            ReadTexts(both.KeyHistory.Presses.Select(press => press.Key))
        );
        Assert.Equal(new[] { "w" }, ReadTexts(one.ActiveKeys));
    }

    [Fact]
    public void ShouldReleaseEveryKeyAtAFocusLoss()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadKeyDown(KeyW, "w", 0);
        keyboard.ReleaseKeys();
        keyboard.ReadKeyUp(KeyW);
        keyboard.ReadKeyDown(KeyW, "w", 10);

        Response.Snapshot snapshot = TakeSnapshot(recorder, 20);

        Assert.Equal(new[] { "w" }, ReadTexts(snapshot.ActiveKeys));
        Assert.Equal(2, snapshot.KeyHistory.Presses.Count);
    }

    [Fact]
    public void ShouldPressAnInputKeyOnceUntilItGoesUp()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKey("a", 0);
        keyboard.ReadInputKey("a", 250);
        Response.Snapshot down = TakeSnapshot(recorder, 260);

        keyboard.ReadInputKey("b", 300);
        keyboard.ReadInputKey("", 320);
        Response.Snapshot up = TakeSnapshot(recorder, 330);

        Assert.Equal(new[] { "a" }, ReadTexts(down.ActiveKeys));
        Assert.Single(down.KeyHistory.Presses);
        Assert.Empty(up.ActiveKeys);
        Assert.Equal(
            new[] { "a", "b" },
            ReadTexts(up.KeyHistory.Presses.Select(press => press.Key))
        );
    }

    private static Response.Snapshot TakeSnapshot(SnapshotRecorder recorder, uint time)
    {
        return recorder.TakePush(new TerminalState(640, 360, 640, 360, DockSide.Top, 0), time)!;
    }

    private static string?[] ReadTexts(IEnumerable<ushort> keys)
    {
        return keys.Select(key => TerminalKey.ToText(key)).ToArray();
    }
}

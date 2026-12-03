using GreyHackTestSupport.Game;
using GreyHackTestSupport.Platform;
using GreyHackTestSupport.Session;
using GreyHackTestSupport.Tests.Support;

namespace GreyHackTestSupport.Tests.Session;

public class SessionFileTests
{
    [Fact]
    public void ShouldReadNoLiveSessionWhoseHostIsMissing()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        session.Write(new SessionRecord(int.MaxValue, 4100, 4200, "player.log", "hash", null));

        SessionRecord? live = session.ReadLive();

        Assert.NotNull(session.Read());
        Assert.Null(live);
    }

    [Fact]
    public void ShouldReadNoLiveSessionWhosePortsDontListen()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        int port = LocalPort.Resolve(0);
        session.Write(
            new SessionRecord(Environment.ProcessId, port, port, "player.log", "hash", null)
        );

        SessionRecord? live = session.ReadLive();

        Assert.Null(live);
    }

    [Fact]
    public void ShouldFindASessionIdleOnlyAfterItsTimeout()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        session.Write(
            new SessionRecord(Environment.ProcessId, 4100, 4200, "player.log", "hash", null)
        );
        session.UpdateLastUse();

        bool idleNow = session.IsIdle(TimeSpan.FromMinutes(1));
        bool idleWithoutTimeout = session.IsIdle(TimeSpan.FromMinutes(-1));

        Assert.False(idleNow);
        Assert.True(idleWithoutTimeout);
    }

    [Fact]
    public void ShouldClearTheStopRequestWithTheSession()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        session.Write(
            new SessionRecord(Environment.ProcessId, 4100, 4200, "player.log", "hash", null)
        );
        session.RequestStop();

        bool hasStopRequest = session.HasStopRequest;
        session.Clear();

        Assert.True(hasStopRequest);
        Assert.False(session.HasStopRequest);
        Assert.Null(session.Read());
    }

    [Fact]
    public void ShouldRoundTripSessionExit()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        File.WriteAllText(Path.Combine(folder.Path, "player.log"), "first\nlast");
        var exit = SessionExit.Create(
            "the game exited on its own",
            137,
            Path.Combine(folder.Path, "player.log")
        );

        session.WriteExit(exit);
        SessionExit? readExit = session.ReadExit();

        Assert.NotNull(readExit);
        Assert.Equal(exit.Reason, readExit.Reason);
        Assert.Equal(137, readExit.GameExitCode);
        Assert.Equal(["first", "last"], readExit.LogTail);
        Assert.EndsWith(": the game exited on its own, game exit code 137", readExit.Describe());
    }
}

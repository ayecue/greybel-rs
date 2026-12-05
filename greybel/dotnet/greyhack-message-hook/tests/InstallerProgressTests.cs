using GreyHackMessageHook.Deploy;

namespace GreyHackMessageHook.Tests;

public class InstallerProgressTests
{
    [Fact]
    public void ShouldCountTheWritesOfThePlannedTotal()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Checked(22, 3));
        progress.Apply(new Progress.Planned(25));
        for (int index = 0; index < 14; index++)
        {
            progress.Apply(new Progress.Written($"/root/a{index}.txt", 10));
        }

        Assert.Equal("14 of 25 written", progress.GetCountText());
        Assert.Equal(14f / 25f, progress.GetFraction());
        Assert.Equal("Written /root/a13.txt", progress.GetStatusText());
        Assert.False(progress.HasEnded());
    }

    [Fact]
    public void ShouldCountWritesWithoutATotalBeforePlanned()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Written("/root/a.txt", 10));

        Assert.Equal("1 written", progress.GetCountText());
        Assert.Equal(0f, progress.GetFraction());
    }

    [Fact]
    public void ShouldShowTheSummaryAfterTheEnd()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Planned(1));
        progress.Apply(new Progress.Compiling("/root/main.src"));
        Assert.Equal("Compiling /root/main.src", progress.GetStatusText());
        progress.Apply(new Progress.Written("/root/main.src", 10));
        progress.Apply(new Progress.Finished(1, 22, 1, 1));
        progress.End("");

        Assert.Equal("Done", progress.GetStatusText());
        Assert.Equal(
            "Written 1 · Unchanged 22 · Deleted 1 · Compiled 1",
            progress.GetSummaryText()
        );
        Assert.Equal(1f, progress.GetFraction());
        Assert.True(progress.HasEnded());
        Assert.False(progress.HasFailure());
    }

    [Fact]
    public void ShouldShowTheFailedCommandOverTheEndMessage()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Failed("compile", "unexpected keyword 'end' at line 3"));
        progress.End("Grey Hack deploy failed");

        Assert.Equal(
            "compile failed: unexpected keyword 'end' at line 3",
            progress.GetStatusText()
        );
        Assert.True(progress.HasFailure());
        Assert.Equal("", progress.GetSummaryText());
    }

    [Fact]
    public void ShouldShowTheEndMessageOfAStoppedDeploy()
    {
        var progress = new InstallerProgress();

        progress.Apply(new Progress.Planned(30));
        progress.End("The deploy session was stopped");

        Assert.Equal("The deploy session was stopped", progress.GetStatusText());
        Assert.True(progress.HasFailure());
        Assert.Equal(0f, progress.GetFraction());
    }
}

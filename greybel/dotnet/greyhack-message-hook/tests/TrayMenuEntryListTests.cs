namespace GreyHackMessageHook.Tests;

public class TrayMenuEntryListTests
{
    [Fact]
    public void ShouldListOnlyTheAboutEntryWithoutRunsAndDeploys()
    {
        List<TrayMenuEntry> entries = TrayMenuEntryList.Create([], []);

        Assert.Equal(["About Greybel"], entries.Select(entry => entry.Label));
        Assert.Equal(TrayMenuEntryKind.About, entries[0].Kind);
    }

    [Fact]
    public void ShouldListTheRunsThenTheDeploysUnderHeadings()
    {
        List<TrayMenuEntry> entries = TrayMenuEntryList.Create(
            [new RunSummary("context-1", "ticker", "Running · 2.0 s")],
            [
                new DeploySummary("session-1", "doom", "14 of 25 written"),
                new DeploySummary(
                    "session-2",
                    "Greybel installer",
                    "Waiting for the previous deploy"
                ),
            ]
        );

        Assert.Equal(
            [
                (TrayMenuEntryKind.About, "About Greybel", ""),
                (TrayMenuEntryKind.Heading, "Runs", ""),
                (TrayMenuEntryKind.Run, "ticker · Running · 2.0 s", "context-1"),
                (TrayMenuEntryKind.Heading, "Deploys", ""),
                (TrayMenuEntryKind.Deploy, "doom · 14 of 25 written", "session-1"),
                (
                    TrayMenuEntryKind.Deploy,
                    "Greybel installer · Waiting for the previous deploy",
                    "session-2"
                ),
            ],
            entries.Select(entry => (entry.Kind, entry.Label, entry.Id))
        );
    }
}

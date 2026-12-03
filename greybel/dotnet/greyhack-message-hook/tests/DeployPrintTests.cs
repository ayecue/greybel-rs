namespace GreyHackMessageHook.Tests;

public class DeployPrintTests
{
    private const string Progress = "\u001b]gb;0,0,1|2,13,4|/root/a.txtabcd\u0007";

    [Fact]
    public void ShouldSeparateProgressLinesFromTheSentencesAfterThem()
    {
        var progressLines = new List<string>();

        string visibleText = DeployPrint.Split(Progress + "\nwritten /root/a.txt", progressLines);

        Assert.Equal([Progress], progressLines);
        Assert.Equal("written /root/a.txt", visibleText);
    }

    [Fact]
    public void ShouldShowNothingOfAPrintOfProgressLinesOnly()
    {
        var progressLines = new List<string>();

        Assert.Null(DeployPrint.Split(Progress + "\n" + Progress, progressLines));
        Assert.Equal(2, progressLines.Count);
    }
}

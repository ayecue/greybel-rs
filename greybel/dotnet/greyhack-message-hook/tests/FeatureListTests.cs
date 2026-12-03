using BepInEx.Configuration;
using GreyHackMessageHook.Protocol;
using GreyHackMessageHook.TerminalExtension;
using NetworkMessages;

namespace GreyHackMessageHook.Tests;

public class FeatureListTests
{
    [Theory]
    [InlineData(null, true)]
    [InlineData("terminal-extension", true)]
    [InlineData("other, terminal-extension ,third", true)]
    [InlineData("", false)]
    [InlineData("other,Terminal-Extension", false)]
    public void ParseValues(string? value, bool target)
    {
        Assert.Equal(target, FeatureList.Contains(value, FeatureList.TerminalExtension));
    }

    [Fact]
    public void CaptureProgramState()
    {
        bool enabled = false;
        var features = new TerminalFeatureMap(() => enabled);

        Assert.False(features.IsEnabled(10));
        enabled = true;
        Assert.False(features.IsEnabled(10));
        Assert.True(features.IsEnabled(11));
        features.Remove(10);
        Assert.True(features.IsEnabled(10));
        features.Clear();
        enabled = false;
        Assert.False(features.IsEnabled(11));
    }

    [Fact]
    public void RejectTerminalOutput()
    {
        string path = Path.GetTempFileName();
        ConfigEntry<string>? previous = Plugin.Features;
        try
        {
            var config = new ConfigFile(path, false);
            Plugin.Features = config.Bind("General", "Features", "", "test");
            TerminalExtensionHost.Clear();
            var print = new PrintSentClientRpc(Array.Empty<byte>(), false, 918273);

            Assert.False(TerminalExtensionHost.ProcessPrint(print, null!));
            Plugin.Features.Value = FeatureList.TerminalExtension;
            Assert.False(TerminalExtensionHost.ProcessPrint(print, null!));
            Assert.False(TerminalExtensionHost.HasSession(print.WindowPid));
            Assert.False(TerminalExtensionHost.CaptureKey(print.WindowPid, "x"));
        }
        finally
        {
            Plugin.Features = previous!;
            TerminalExtensionHost.Clear();
            File.Delete(path);
        }
    }
}

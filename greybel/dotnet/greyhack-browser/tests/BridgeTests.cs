using GreyHackBrowser.Native;
using GreyHackBrowser.Tests.Support;

namespace GreyHackBrowser.Tests;

/// <summary>The plugin's generated bindings against the Rust bridge and a real Ultralight.</summary>
public class BridgeTests
{
    [Fact]
    public void ShouldLoadPagesAndReportTheirStages()
    {
        using var session = new BridgeSession();
        var (view, _) = session.CreateView(40, 20);

        session.LoadHtml(view, "<p>stages</p>");
        session.WaitFor(e =>
            e.Kind == BrowserEventKind.Load && e.View == view && e.Stage == BrowserLoadStage.Finish
        );

        Assert.Equal(
            [BrowserLoadStage.Begin, BrowserLoadStage.DomReady, BrowserLoadStage.Finish],
            session.Events.Where(e => e.Kind == BrowserEventKind.Load).Select(e => e.Stage)
        );
    }

    [Fact]
    public void ShouldPassCommandsWithTheViewToken()
    {
        using var session = new BridgeSession();
        var (view, token) = session.CreateView(40, 20);

        session.LoadHtml(view, "<p>commands</p>");
        session.EvaluateScript(view, "__ulb_nc__('wrong', 'button', 'Main')");
        session.EvaluateScript(view, $"__ulb_nc__('{token}', 'button', 'Main ünïcode')");
        session.WaitFor(e => e.Kind == BrowserEventKind.Command);

        var command = Assert.Single(session.Events, e => e.Kind == BrowserEventKind.Command);

        Assert.Equal(
            (view, "button", "Main ünïcode"),
            (command.View, command.Name, command.Argument)
        );
    }

    [Fact]
    public void ShouldCopyFramesFromTheBottomRowUp()
    {
        using var session = new BridgeSession();
        var (view, _) = session.CreateView(40, 20);

        session.LoadHtml(
            view,
            "<style>html, body { margin: 0; }</style>"
                + "<div style='height: 10px; background: #ff0000'></div>"
                + "<div style='height: 10px; background: #0000ff'></div>"
        );
        session.WaitFor(e =>
            e.Kind == BrowserEventKind.Load && e.Stage == BrowserLoadStage.DomReady
        );

        var (width, height, pixels) = session.WaitForFrame(view);

        Assert.Equal((40u, 20u), (width, height));
        Assert.Equal(new byte[] { 255, 0, 0, 255 }, pixels[..4]);
        Assert.Equal(new byte[] { 0, 0, 255, 255 }, pixels[^4..]);
    }
}

using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using GreyHackBrowser.Native;

namespace GreyHackBrowser.Tests.Support;

/// <summary>The bridge started on a plugin folder made of the SDK in <c>ULTRALIGHT_SDK</c>; stops when disposed.</summary>
internal sealed unsafe class BridgeSession : IDisposable
{
    private readonly string folder;

    public List<ReceivedEvent> Events { get; } = [];

    static BridgeSession()
    {
        NativeLibrary.SetDllImportResolver(typeof(BridgeSession).Assembly, ResolveBridge);
    }

    public BridgeSession()
    {
        string sdk = Environment.GetEnvironmentVariable("ULTRALIGHT_SDK") ?? "";

        Assert.SkipWhen(sdk.Length == 0, "ULTRALIGHT_SDK names no extracted Ultralight SDK");
        folder = Path.Combine(
            Path.GetTempPath(),
            $"greyhack-browser-tests-{Environment.ProcessId}"
        );

        if (Directory.Exists(folder))
            Directory.Delete(folder, true);

        Directory.CreateDirectory(folder);

        foreach (string file in Directory.GetFiles(Path.Combine(sdk, "bin")))
            File.CreateSymbolicLink(Path.Combine(folder, Path.GetFileName(file)), file);

        Directory.CreateSymbolicLink(
            Path.Combine(folder, "resources"),
            Path.Combine(sdk, "resources")
        );

        byte[] path = Encoding.UTF8.GetBytes(folder);
        BrowserStartStatus status;

        fixed (byte* data = path)
            status = NativeMethods.greyhack_browser_start(data, (nuint)path.Length);

        Poll();
        Assert.Equal(BrowserStartStatus.Success, status);
    }

    public (uint View, string Token) CreateView(uint width, uint height)
    {
        byte* token = stackalloc byte[32];
        uint view = NativeMethods.greyhack_browser_view_create(width, height, token);

        Assert.NotEqual(0u, view);
        return (view, Encoding.ASCII.GetString(token, 32));
    }

    public void LoadHtml(uint view, string html)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(html);

        fixed (byte* data = bytes)
            NativeMethods.greyhack_browser_view_load_html(view, data, (nuint)bytes.Length);
    }

    public void EvaluateScript(uint view, string script)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(script);

        fixed (byte* data = bytes)
            NativeMethods.greyhack_browser_view_evaluate_script(view, data, (nuint)bytes.Length);
    }

    /// <summary>Reads events until one matches; fails after ten seconds.</summary>
    public void WaitFor(Func<ReceivedEvent, bool> predicate)
    {
        var deadline = DateTime.UtcNow.AddSeconds(10);

        while (!Events.Any(predicate))
        {
            Assert.True(DateTime.UtcNow < deadline, "no matching event");
            Thread.Sleep(10);
            Poll();
        }
    }

    /// <summary>Waits for a frame and returns its size and BGRA pixels from the bottom row up.</summary>
    public (uint Width, uint Height, byte[] Pixels) WaitForFrame(uint view)
    {
        var deadline = DateTime.UtcNow.AddSeconds(10);
        byte[] pixels = [];
        uint width = 0;
        uint height = 0;

        while (true)
        {
            BrowserFrame frame;
            BrowserFrameStatus status;

            fixed (byte* data = pixels)
                status = NativeMethods.greyhack_browser_view_copy_frame(
                    view,
                    data,
                    width,
                    height,
                    &frame
                );

            if (status == BrowserFrameStatus.NewFrame)
                return (width, height, pixels);

            if (status == BrowserFrameStatus.SizeMismatch)
            {
                (width, height) = (frame.width, frame.height);
                pixels = new byte[width * height * 4];
                continue;
            }

            Assert.Equal(BrowserFrameStatus.NoNewFrame, status);
            Assert.True(DateTime.UtcNow < deadline, "no frame was rendered");
            Thread.Sleep(10);
        }
    }

    public void Dispose()
    {
        NativeMethods.greyhack_browser_stop();

        if (Directory.Exists(folder))
            Directory.Delete(folder, true);
    }

    private void Poll()
    {
        BrowserEvent browserEvent;

        while (NativeMethods.greyhack_browser_next_event(&browserEvent))
        {
            Events.Add(
                new ReceivedEvent(
                    browserEvent.kind,
                    browserEvent.view,
                    browserEvent.stage,
                    Read(browserEvent.name),
                    Read(browserEvent.argument),
                    Read(browserEvent.message)
                )
            );
        }
    }

    private static string Read(BrowserText text) =>
        text.length == 0 ? "" : Encoding.UTF8.GetString(text.data, (int)text.length);

    /// <summary>The bridge Cargo built for the tests in the repository's target folder.</summary>
    private static IntPtr ResolveBridge(
        string name,
        Assembly assembly,
        DllImportSearchPath? searchPath
    )
    {
        string rust = typeof(BridgeSession)
            .Assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
            .Single(attribute => attribute.Key == "GreybelRust")
            .Value!;
        string target =
            Environment.GetEnvironmentVariable("CARGO_TARGET_DIR")
            ?? Path.Combine(rust, "..", "..", "target");
        string file =
            RuntimeInformation.IsOSPlatform(OSPlatform.Windows) ? $"{name}.dll"
            : RuntimeInformation.IsOSPlatform(OSPlatform.OSX) ? $"lib{name}.dylib"
            : $"lib{name}.so";

        return NativeLibrary.Load(Path.Combine(target, "debug", file));
    }
}

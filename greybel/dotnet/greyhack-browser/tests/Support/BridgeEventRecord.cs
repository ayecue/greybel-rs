using GreyHackBrowser.Native;

namespace GreyHackBrowser.Tests.Support;

/// <summary>A bridge event with its text copied.</summary>
internal sealed record BridgeEventRecord(
    BrowserEventKind Kind,
    uint View,
    BrowserLoadStage Stage,
    string Name,
    string Argument,
    string Message,
    string Text,
    bool TrustedInput
);

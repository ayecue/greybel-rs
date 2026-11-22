using Typecast.Json.Tests.Declarations;

namespace Typecast.Json.Tests.Support;

public static class DeclarationSupport
{
    public const string SettingsText =
        "{\"name\":\"tool\",\"maxChars\":160000,\"greeting\":\"hello\",\"level\":\"Warning\",\"signal\":\"Hang\","
        + "\"extensions\":[\"src\",\"gs\"],\"levels\":{\"Info\":\"Hang\",\"Error\":\"Kill\"},"
        + "\"features\":{\"number-literals\":false},\"variables\":{},"
        + "\"aliases\":{\"ls\":[\"dir\"]},\"lineLimits\":{\"textPerLine\":80,\"tagsPerLine\":12},\"ratio\":-0.25}";

    public static Settings CreateSettings() =>
        new(
            level: Level.Warning,
            signal: Signal.Hang,
            levels: new Dictionary<Level, Signal>
            {
                [Level.Info] = Signal.Hang,
                [Level.Error] = Signal.Kill,
            },
            aliases: new Dictionary<string, IReadOnlyList<string>> { ["ls"] = ["dir"] },
            lineLimits: new LineLimits(textPerLine: 80, tagsPerLine: 12),
            ratio: -0.25
        );
}

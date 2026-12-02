using System.Text.Json;
using GreyHackTestSupport.Game;

namespace GreyHackTestSupport.Session;

/// <summary>
/// How a game session ended, written to the work folder's <c>headless-exit.json</c> so a vanished game copy can be
/// explained afterwards. On macOS and Linux an exit code of 128 + N means the game ended by signal N.
/// </summary>
internal sealed record SessionExit(
    DateTimeOffset Time,
    string Reason,
    int? GameExitCode,
    IReadOnlyList<string> LogTail
)
{
    private const int LogTailLength = 40;

    public static SessionExit Create(string reason, int? gameExitCode, string log) =>
        new(DateTimeOffset.Now, reason, gameExitCode, GameLog.ReadTail(log, LogTailLength));

    public static SessionExit? Parse(string json)
    {
        try
        {
            return JsonSerializer.Deserialize<SessionExit>(json, GameConnection.JsonOptions);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    public string ToJson() => JsonSerializer.Serialize(this, GameConnection.JsonOptions);

    public string Describe()
    {
        string code = GameExitCode is { } exitCode ? $", game exit code {exitCode}" : "";
        return $"the previous game session ended at {Time:yyyy-MM-dd HH:mm:ss}: {Reason}{code}";
    }
}

using System.Text.Json;
using GreyHackTestSupport.Game;

namespace GreyHackTestSupport.Session;

internal sealed record SessionRecord(int Pid, int Port, int TestPort, string Log)
{
    public static SessionRecord Create(int pid, GameConnection connection) =>
        new(pid, connection.Port, connection.TestPort, connection.Log);

    public static SessionRecord? Parse(string json)
    {
        try
        {
            return JsonSerializer.Deserialize<SessionRecord>(json, GameConnection.JsonOptions);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    public string ToJson() => JsonSerializer.Serialize(this, GameConnection.JsonOptions);
}

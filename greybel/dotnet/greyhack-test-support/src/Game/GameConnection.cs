using System.Text.Json;

namespace GreyHackTestSupport.Game;

internal sealed record GameConnection(int Port, int TestPort, string Log)
{
    /// <summary>Uses camelCase for compatibility with test JSON readers.</summary>
    public static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web);

    public string ToJson() => JsonSerializer.Serialize(this, JsonOptions);
}

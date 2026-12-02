using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using JsonReader = Typecast.Json.Read.JsonReader;
using JsonWriter = Typecast.Json.Write.JsonWriter;

namespace GreyHackMessageHook.Tests.Support;

/// <summary>Converts generated terminal values to and from the shared fixtures' JSON form.</summary>
internal static class CommandJson
{
    public static Command Read(JToken json)
    {
        return JsonReader.Parse(json.ToString(Formatting.None)).ReadDocument(Command.ReadJson);
    }

    public static Response ReadResponse(JToken json)
    {
        return JsonReader.Parse(json.ToString(Formatting.None)).ReadDocument(Response.ReadJson);
    }

    public static JToken Write(Command command)
    {
        var writer = new JsonWriter();
        command.WriteJson(writer);
        return JToken.Parse(writer.GetText());
    }

    public static JToken WriteResponse(Response response)
    {
        var writer = new JsonWriter();
        response.WriteJson(writer);
        return JToken.Parse(writer.GetText());
    }
}

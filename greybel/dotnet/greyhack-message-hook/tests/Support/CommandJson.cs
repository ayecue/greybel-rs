using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using JsonReader = Typecast.Json.Read.JsonReader;
using JsonWriter = Typecast.Json.Write.JsonWriter;

namespace GreyHackMessageHook.Tests.Support;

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

    /// <summary>
    /// Whether <paramref name="first"/> and <paramref name="second"/> are the same JSON, numbers compared by value:
    /// the JSON writers write an <c>f64</c> of 2.0 as <c>2</c>, which the fixtures write as <c>2.0</c>.
    /// </summary>
    public static bool AreEqual(JToken? first, JToken? second)
    {
        if (
            first is JValue { Type: JTokenType.Integer or JTokenType.Float } firstNumber
            && second is JValue { Type: JTokenType.Integer or JTokenType.Float } secondNumber
        )
        {
            return Convert.ToDouble(firstNumber.Value) == Convert.ToDouble(secondNumber.Value);
        }
        if (first is JContainer firstContainer && second is JContainer secondContainer)
        {
            if (first.Type != second.Type || firstContainer.Count != secondContainer.Count)
            {
                return false;
            }
            if (first is JObject firstObject && second is JObject secondObject)
            {
                return firstObject
                    .Properties()
                    .All(property => AreEqual(property.Value, secondObject[property.Name]));
            }
            return firstContainer
                .Children()
                .Zip(secondContainer.Children())
                .All(pair => AreEqual(pair.First, pair.Second));
        }
        return JToken.DeepEquals(first, second);
    }

    public static JToken WriteResponse(Response response)
    {
        var writer = new JsonWriter();
        response.WriteJson(writer);
        return JToken.Parse(writer.GetText());
    }
}

using Typecast.Json.Errors;
using Typecast.Json.Read;
using Typecast.Json.Tests.LimitsSchema;
using Typecast.Json.Tests.PanelSchema;
using Typecast.Json.Tests.ScreenSchema;
using Typecast.Json.Tests.Support;

namespace Typecast.Json.Tests;

public class ImportTests
{
    [Fact]
    public void ShouldUseTheClassesOfTheImportedSchema()
    {
        var screen = new Screen(new Limits(80, 4), Level.Info, 3);
        var text = JsonText.Write(screen.WriteJson);

        Assert.Equal(
            "{\"limits\":{\"textPerLine\":80,\"tagsPerLine\":4},\"level\":\"Info\",\"lines\":3}",
            text
        );
        Assert.Equal(text, JsonText.Write(Screen.ReadJson(JsonReader.Parse(text)).WriteJson));
        Assert.IsType<Limits>(new Screen().Limits);
    }

    [Fact]
    public void ShouldWriteTheFieldsOfAFlattenedImportedStructBesideItsOwn()
    {
        var terminal = Terminal.ReadJson(JsonReader.Parse("{\"name\":\"t\",\"textPerLine\":40}"));

        Assert.Equal(("t", 40u), (terminal.Name, terminal.TextPerLine));
        Assert.Equal("{\"name\":\"t\",\"textPerLine\":40}", JsonText.Write(terminal.WriteJson));
    }

    [Fact]
    public void ShouldValidateAnImportedTypeAsItsSchemaDeclaresItAlsoUnderAnAlias()
    {
        Assert.Throws<JsonValidationException>(() =>
            Panel.ReadJson(JsonReader.Parse("{\"limits\":{\"textPerLine\":0}}", validates: true))
        );
        Assert.Equal(Level.Info, new Panel().Level);
    }
}

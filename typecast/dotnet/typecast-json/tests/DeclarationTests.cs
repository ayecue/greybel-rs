using Typecast.Json.Errors;
using Typecast.Json.Read;
using Typecast.Json.Tests.Declarations;
using Typecast.Json.Tests.Support;
using Typedef.Core.Validation;

namespace Typecast.Json.Tests;

public class DeclarationTests
{
    [Fact]
    public void ShouldWriteTheTextTheRustAndTypeScriptCodecsWrite()
    {
        Assert.Equal(
            SettingsFixture.SettingsText,
            JsonText.Write(SettingsFixture.CreateSettings().WriteJson)
        );
    }

    [Fact]
    public void ShouldReadAFieldByItsPreviousNameAndWriteItByItsName()
    {
        var account = Account.ReadJson(JsonReader.Parse("{\"userName\":\"root\"}"));

        Assert.Equal("root", account.Login);
        Assert.Equal("{\"login\":\"root\"}", JsonText.Write(account.WriteJson));
    }

    [Fact]
    public void ShouldWriteAndReadAFieldByItsJsonName()
    {
        var tool = new Tool("./tool.json");

        Assert.StartsWith("{\"$schema\":\"./tool.json\",", JsonText.Write(tool.WriteJson));
        Assert.Equal(
            "./tool.json",
            Tool.ReadJson(JsonReader.Parse("{\"$schema\":\"./tool.json\"}")).Schema
        );
    }

    [Fact]
    public void ShouldWriteAndReadTheMembersOfAnEnumerationTaggedLowerCaseInLowercase()
    {
        var tool = new Tool(dialect: Dialect.MiniScript);

        Assert.EndsWith("\"dialect\":\"miniscript\"}", JsonText.Write(tool.WriteJson));
        Assert.Equal(
            Dialect.MiniScript,
            Tool.ReadJson(JsonReader.Parse("{\"dialect\":\"miniscript\"}")).Dialect
        );
    }

    [Fact]
    public void ShouldReadAStructBackAsItWasWritten()
    {
        var read = Settings.ReadJson(JsonReader.Parse(SettingsFixture.SettingsText));

        Assert.Equal(SettingsFixture.SettingsText, JsonText.Write(read.WriteJson));
        Assert.Equal((Level?)Level.Warning, read.Level);
        Assert.Equal(["dir"], read.Aliases!["ls"]);
    }

    [Fact]
    public void ShouldWriteNullableValuesAsNull()
    {
        Assert.Equal(
            "{\"textPerLine\":256,\"tagsPerLine\":null}",
            JsonText.Write(new LineLimits().WriteJson)
        );
    }

    [Fact]
    public void ShouldReadTheDefaultsOfAbsentFields()
    {
        var read = Settings.ReadJson(JsonReader.Parse("{}"));

        Assert.Equal(JsonText.Write(new Settings().WriteJson), JsonText.Write(read.WriteJson));
    }

    [Fact]
    public void ShouldReadFieldsInAnyOrderAndSkipUnknownOnes()
    {
        var read = LineLimits.ReadJson(
            JsonReader.Parse(
                "{ \"unknown\": [1, {\"a\": null}], \"tagsPerLine\": 4, \"textPerLine\": 9 }"
            )
        );

        Assert.Equal((9u, (uint?)4), (read.TextPerLine, read.TagsPerLine));
    }

    [Fact]
    public void ShouldWriteTheFieldsOfExtendedStructsIntoOneObject()
    {
        var program = new ScheduledProgram("backup", ["-q"], "guest", 30);
        var text = JsonText.Write(program.WriteJson);

        Assert.Equal(
            "{\"name\":\"backup\",\"params\":[\"-q\"],\"user\":\"guest\",\"delay\":30}",
            text
        );
        Assert.Equal(
            text,
            JsonText.Write(ScheduledProgram.ReadJson(JsonReader.Parse(text)).WriteJson)
        );
    }

    [Theory]
    [InlineData("{\"set-name\":\"a\"}")]
    [InlineData("{\"reset-all\":{}}")]
    public void ShouldReadAKebabCaseUnionBackAsItWasWritten(string text)
    {
        Assert.Equal(text, JsonText.Write(Change.ReadJson(JsonReader.Parse(text)).WriteJson));
    }

    [Fact]
    public void ShouldRejectUnknownFieldsOfStructsAndVariantsWhenTheReaderRejectsThem()
    {
        var program = Assert.Throws<JsonDecodeException>(() =>
            ScheduledProgram.ReadJson(
                JsonReader.Parse(
                    "{\"name\":\"a\",\"delay\":1,\"usr\":\"b\"}",
                    rejectsUnknownFields: true
                )
            )
        );
        var output = Assert.Throws<JsonDecodeException>(() =>
            Output.ReadJson(
                JsonReader.Parse(
                    "{\"File\":{\"path\":\"/a\",\"apend\":true}}",
                    rejectsUnknownFields: true
                )
            )
        );

        Assert.Equal(
            "`usr` at line 1, column 23: `usr` isn't a field of `ScheduledProgram`",
            program.Message
        );
        Assert.Equal(
            "`File.apend` at line 1, column 22: `apend` isn't a field of `Output.File`",
            output.Message
        );
        Assert.Equal(
            "`Nothing.x` at line 1, column 13: `x` isn't a field of `Output.Nothing`",
            Assert
                .Throws<JsonDecodeException>(() =>
                    Output.ReadJson(
                        JsonReader.Parse("{\"Nothing\":{\"x\":1}}", rejectsUnknownFields: true)
                    )
                )
                .Message
        );
    }

    [Fact]
    public void ShouldSkipUnknownFieldsByDefault()
    {
        var read = ScheduledProgram.ReadJson(
            JsonReader.Parse("{\"name\":\"a\",\"delay\":1,\"usr\":\"b\"}")
        );

        Assert.Equal(1u, read.Delay);
    }

    [Fact]
    public void ShouldReadKebabCaseRecordKeys()
    {
        var read = Settings.ReadJson(JsonReader.Parse("{\"features\":{\"map-shorthand\":true}}"));

        Assert.True(read.Features[Feature.MapShorthand]);
        Assert.True(
            Settings.ReadJson(JsonReader.Parse("{\"features\":{\"Strict\":true}}")).Features[
                Feature.StrictMode
            ]
        );
        Assert.ThrowsAny<Exception>(() =>
            Settings.ReadJson(JsonReader.Parse("{\"features\":{\"MapShorthand\":true}}"))
        );
    }

    [Theory]
    [InlineData("{\"Text\":\"hi\"}")]
    [InlineData("{\"File\":{\"path\":\"/log\",\"append\":true}}")]
    [InlineData("{\"Nothing\":{}}")]
    public void ShouldReadAUnionBackAsItWasWritten(string text)
    {
        Assert.Equal(text, JsonText.Write(Output.ReadJson(JsonReader.Parse(text)).WriteJson));
    }

    [Fact]
    public void ShouldReadOverlaysWithAbsentAndNullFields()
    {
        var profile = Profile.ReadJson(
            JsonReader.Parse(
                "{\"settings\":{\"maxChars\":100,\"lineLimits\":null},\"program\":null}"
            )
        );

        Assert.Null(profile.Program);
        Assert.Equal((uint?)100, profile.Settings!.MaxChars);
        Assert.True(profile.Settings.LineLimits.HasValue);
        Assert.Null(profile.Settings.LineLimits.Value);
        Assert.Null(profile.Settings.Name);
    }

    [Fact]
    public void ShouldReportAMissingRequiredFieldAtItsObject()
    {
        var exception = Assert.Throws<JsonDecodeException>(() =>
            GameProgram.ReadJson(JsonReader.Parse("{\n  \"user\": \"root\"\n}"))
        );

        Assert.Equal("the field `name` is missing", exception.Failure);
        Assert.Equal(new JsonLocation("", 1, 1), exception.Location);
    }

    [Fact]
    public void ShouldReportThePathLineAndColumnOfAValueOfAnotherType()
    {
        var exception = Assert.Throws<JsonDecodeException>(() =>
            Settings.ReadJson(
                JsonReader.Parse("{\n  \"lineLimits\": {\n    \"textPerLine\": \"many\"\n  }\n}")
            )
        );

        Assert.Equal(
            "`lineLimits.textPerLine` at line 3, column 20: expected a number, not a string",
            exception.Message
        );
    }

    [Fact]
    public void ShouldReportWhereAValueViolatesItsRequirement()
    {
        var length = Assert.Throws<JsonValidationException>(() =>
            Settings.ReadJson(
                JsonReader.Parse("{\"aliases\":{\"ls\":[],\"\":[\"x\"]}}", validates: true)
            )
        );
        var minimum = Assert.Throws<JsonValidationException>(() =>
            Settings.ReadJson(JsonReader.Parse("{\"maxChars\": 0}", validates: true))
        );

        Assert.Equal(
            "`aliases[\"\"]` at line 1, column 21: fewer bytes, items or entries than the 1 required",
            length.Message
        );
        Assert.Equal(Requirement.Minimum, minimum.Requirement);
        Assert.Equal("`maxChars` at line 1, column 14: below the minimum of 1", minimum.Message);
    }

    [Fact]
    public void ShouldSkipRequirementsWithoutValidation()
    {
        Assert.Equal(0u, Settings.ReadJson(JsonReader.Parse("{\"maxChars\": 0}")).MaxChars);
    }

    [Theory]
    [InlineData("{\"Pipe\":{}}", "`Pipe` at line 1, column 9: `Pipe` isn't a variant of `Output`")]
    [InlineData(
        "{\"Text\":\"a\",\"Nothing\":{}}",
        "line 1, column 1: a union value is an object with exactly one entry, named after its variant"
    )]
    public void ShouldRejectAnUnknownOrSecondVariant(string text, string message)
    {
        Assert.Equal(
            message,
            Assert
                .Throws<JsonDecodeException>(() => Output.ReadJson(JsonReader.Parse(text)))
                .Message
        );
    }

    [Fact]
    public void ShouldRejectAnUnknownMember()
    {
        var exception = Assert.Throws<JsonDecodeException>(() =>
            Settings.ReadJson(JsonReader.Parse("{\"level\":\"Loud\"}"))
        );

        Assert.Equal(
            "`level` at line 1, column 10: `Loud` isn't a member of `Level`; the members are `Info`, `Warning`, `Error`",
            exception.Message
        );
    }

    [Fact]
    public void ShouldReadTheLastEntryOfAKeyThatAppearsTwiceAsJsonParseDoes()
    {
        Assert.Equal(
            "b",
            Settings.ReadJson(JsonReader.Parse("{\"name\":\"a\",\"name\":\"b\"}")).Name
        );
        Assert.Equal(
            Signal.Kill,
            Settings
                .ReadJson(JsonReader.Parse("{\"levels\":{\"Info\":\"Hang\",\"Info\":\"Kill\"}}"))
                .Levels[Level.Info]
        );
        Assert.Equal(
            256u,
            LineLimits.ReadJson(JsonReader.Parse("{\"other\":1,\"other\":2}")).TextPerLine
        );
    }

    [Fact]
    public void ShouldReadAnIntegerWrittenWithAFractionOrAnExponentAsJsonParseDoes()
    {
        var limits = LineLimits.ReadJson(
            JsonReader.Parse("{\"textPerLine\":1.0,\"tagsPerLine\":1e2}")
        );

        Assert.Equal(1u, limits.TextPerLine);
        Assert.Equal(100u, limits.TagsPerLine);
        Assert.Equal(
            "`textPerLine` at line 1, column 16: expected an integer, not a fraction",
            Assert
                .Throws<JsonDecodeException>(() =>
                    LineLimits.ReadJson(JsonReader.Parse("{\"textPerLine\":1.5}"))
                )
                .Message
        );
    }

    [Fact]
    public void ShouldReportASyntaxErrorBeforeTheValuesBeforeIt()
    {
        var exception = Assert.Throws<JsonDecodeException>(() =>
            Settings.ReadJson(JsonReader.Parse("{\"maxChars\":\"many\",}"))
        );

        Assert.Equal("line 1, column 20: expected a key", exception.Message);
    }
}

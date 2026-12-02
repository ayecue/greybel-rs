using Typecast.Termbase.Read;
using Typecast.Termbase.Tests.GaugeSchema;
using Typecast.Termbase.Tests.RulerSchema;
using Typecast.Termbase.Write;

namespace Typecast.Termbase.Tests;

public class ImportMinorTest
{
    [Fact]
    public void ShouldWriteAndReadTheImportedTypesAtTheMinorOfTheirSchemaThatTheMinorImports()
    {
        var gauge = new Gauge(
            new Ruler(3, 7),
            [new Ruler(marks: 2)],
            Unit.Inch,
            new Reading.Measured(new Ruler(marks: 9))
        );
        var writer = new TermbaseWriter { Minor = 0 };

        gauge.Write(writer);

        var reader = new TermbaseReader(writer.ToString()) { Minor = 0 };
        var read = Gauge.Read(reader);

        reader.VerifyEnd();
        Assert.Equal(
            (7u, 2u, Unit.Inch, "gauge"),
            (read.Ruler.Marks, read.Rulers[0].Marks, read.Unit, read.Label)
        );
        Assert.Equal(9u, Assert.IsType<Reading.Measured>(read.Reading).Value.Marks);
        Assert.Equal((0, 0), (writer.Minor, reader.Minor));
    }
}

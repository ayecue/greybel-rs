using Duplex.Tests.Measure;
using Duplex.Tests.Units;
using BinaryReader = Typecast.Binary.Read.BinaryReader;
using BinaryWriter = Typecast.Binary.Write.BinaryWriter;

namespace Duplex.Tests;

public class ImportTests
{
    [Fact]
    public void ShouldWriteAnImportedTypeAtTheMinorOfItsSchemaThatTheProtocolMinorImports()
    {
        var normalize = new Normalize(new Length(3, Unit.Inch, 2));
        var writer = new BinaryWriter { Minor = 0 };

        normalize.Write(writer);

        var reader = new BinaryReader(writer.ToArray()) { Minor = 0 };
        var read = Normalize.Read(reader);

        Assert.Equal(
            (3u, Unit.Inch, (byte)2),
            (read.Length.Value, read.Length.Unit, read.Length.Precision)
        );
        Assert.Equal(0, writer.Minor);
    }
}

using Typecast.Binary.Read;
using Typecast.Binary.Write;

namespace Typecast.Binary.Tests.Support;

public static class BinaryCodecFixture
{
    public static byte[] Encode(Action<BinaryWriter> write)
    {
        var writer = new BinaryWriter();

        write(writer);

        return writer.ToArray();
    }

    public static T Decode<T>(Func<BinaryReader, T> read, byte[] bytes)
    {
        var reader = new BinaryReader(bytes);
        var value = read(reader);

        reader.VerifyEnd();

        return value;
    }
}

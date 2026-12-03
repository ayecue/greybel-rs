using Typecast.Termbase.Read;
using Typecast.Termbase.Write;

namespace Typecast.Termbase.Tests.Support;

public static class TermbaseCodecFixture
{
    /// <summary>The numbers, <c>|</c>, then the strings, as the Rust codec writes a value on its own.</summary>
    public static string Encode(Action<TermbaseWriter> write)
    {
        var writer = new TermbaseWriter();

        write(writer);

        return writer.Values + "|" + writer.Buffer;
    }

    public static T Decode<T>(Func<TermbaseReader, T> read, string text)
    {
        var separator = text.IndexOf('|');
        var reader = new TermbaseReader(
            text.Substring(0, separator),
            text.Substring(separator + 1)
        );
        var value = read(reader);

        reader.VerifyEnd();

        return value;
    }

    public static string CreateText(params ushort[] units)
    {
        return new string(units.Select(unit => (char)(0x4000 + unit)).ToArray());
    }
}

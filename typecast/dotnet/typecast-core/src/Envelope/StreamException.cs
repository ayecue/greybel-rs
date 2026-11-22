#nullable enable
using System;

namespace Typecast.Core.Envelope;

/// <summary>A byte stream whose records aren't framed correctly.</summary>
public sealed class StreamException : Exception
{
    private StreamException(string message)
        : base(message) { }

    public static StreamException CreateRecordSize(long length, int maximum) =>
        new($"a record of {length} bytes is longer than {maximum}");

    public static StreamException CreateHeaderSize(int maximum) =>
        new($"a record's header takes more than {maximum} bytes");

    public static StreamException CreateIncomplete() => new("the bytes end inside a record");
}

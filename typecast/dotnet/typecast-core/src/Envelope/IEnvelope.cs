#nullable enable

namespace Typecast.Core.Envelope;

/// <summary>
/// How a codec frames each record of a byte stream: a header before it and a footer after it, such as the length
/// of a binary record or the newline after a JSON record.
/// </summary>
public interface IEnvelope
{
    /// <summary>The most bytes <see cref="CreateHeader"/> writes.</summary>
    int MaxHeaderBytes { get; }

    /// <summary>The longest record a header of at most <see cref="MaxHeaderBytes"/> frames.</summary>
    int MaxRecordBytes { get; }

    /// <summary>The bytes written after a record.</summary>
    byte[] Footer { get; }

    byte[] CreateHeader(int length);

    /// <summary>
    /// The record starting at <paramref name="start"/> of <paramref name="bytes"/>, which are read up to
    /// <paramref name="end"/>, or <c>null</c> while it is incomplete.
    /// </summary>
    /// <exception cref="StreamException">A record longer than <paramref name="maxLength"/> or a malformed header.</exception>
    RecordSpan? FindRecord(byte[] bytes, int start, int end, int maxLength);
}

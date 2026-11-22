#nullable enable

namespace Typecast.Core.Envelope;

/// <summary>Where a record lies in a byte stream: its bytes at <c>Start..End</c>, and the stream continues at <c>Next</c>.</summary>
public readonly struct RecordSpan
{
    public RecordSpan(int start, int end, int next)
    {
        Start = start;
        End = end;
        Next = next;
    }

    public int Start { get; }

    public int End { get; }

    public int Next { get; }
}

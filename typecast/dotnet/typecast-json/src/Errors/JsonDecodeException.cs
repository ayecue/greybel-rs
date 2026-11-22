#nullable enable
using System;

namespace Typecast.Json.Errors;

/// <summary>A document that isn't JSON, or a value that isn't one of its type.</summary>
public sealed class JsonDecodeException : Exception
{
    public JsonDecodeException(string failure, JsonLocation location)
        : base($"{location}: {failure}")
    {
        Failure = failure;
        Location = location;
    }

    public string Failure { get; }

    public JsonLocation Location { get; }
}

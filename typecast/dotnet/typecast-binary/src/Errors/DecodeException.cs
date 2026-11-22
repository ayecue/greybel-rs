#nullable enable
using System;

namespace Typecast.Binary.Errors;

/// <summary>Input that isn't a binary encoding of the type read.</summary>
public sealed class DecodeException : Exception
{
    public DecodeException(string message)
        : base(message) { }
}

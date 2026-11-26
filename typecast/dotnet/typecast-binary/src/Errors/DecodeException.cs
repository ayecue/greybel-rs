#nullable enable
using System;

namespace Typecast.Binary.Errors;

public sealed class DecodeException : Exception
{
    public DecodeException(string message)
        : base(message) { }
}

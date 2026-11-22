#nullable enable
using System;

namespace Typecast.Binary.Errors;

public sealed class EncodeException : Exception
{
    public EncodeException(EncodeFailure failure)
        : base("the version written doesn't declare the value")
    {
        Failure = failure;
    }

    public EncodeFailure Failure { get; }
}

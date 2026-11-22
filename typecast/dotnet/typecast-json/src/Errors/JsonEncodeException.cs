#nullable enable
using System;

namespace Typecast.Json.Errors;

public sealed class JsonEncodeException : Exception
{
    public JsonEncodeException(JsonEncodeFailure failure)
        : base($"a value couldn't be encoded: {Describe(failure)}")
    {
        Failure = failure;
    }

    public JsonEncodeFailure Failure { get; }

    private static string Describe(JsonEncodeFailure failure) =>
        failure switch
        {
            JsonEncodeFailure.NonFinite =>
                "a number is NaN or infinite, which JSON can't represent",
            _ => "the version written doesn't declare the value",
        };
}

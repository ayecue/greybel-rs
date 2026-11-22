#nullable enable
using System;

namespace Typecast.Json.Errors;

public enum JsonEncodeFailure
{
    NonFinite,

    /// <summary>The value's variant or member is newer than the minor version written.</summary>
    Unavailable,
}

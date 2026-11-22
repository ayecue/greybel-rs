#nullable enable
using System;

namespace Typecast.Binary.Errors;

public enum EncodeFailure
{
    /// <summary>The value's variant or member is newer than the minor version written.</summary>
    Unavailable,
}

#nullable enable
using System;

namespace Typecast.Termbase;

/// <summary>
/// A number or string that isn't its field's value, such as <c>spans[12].u is 0.5, not an integer</c>.
/// </summary>
public sealed class FieldException : Exception
{
    public FieldException(uint? variant, string message)
        : base(message)
    {
        Variant = variant;
    }

    /// <summary>The index of the outermost union variant being read.</summary>
    public uint? Variant { get; }

    /// <summary>The failure inside union variant <paramref name="index"/>.</summary>
    public FieldException WithVariant(uint index) => new FieldException(index, Message);
}

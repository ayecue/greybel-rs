#nullable enable
using System;
using System.Collections.Generic;

namespace Typedef.Core.Validation;

/// <summary>
/// A value that violates a requirement of its declared type. <see cref="Path"/> contains each field index within its
/// container, list item index or record entry index, from outermost to innermost; it is empty for the validated value
/// itself.
/// </summary>
public sealed class ValidationException : Exception
{
    public ValidationException(Requirement requirement, IReadOnlyList<uint> path)
        : base($"{DescribeRequirement(requirement)} at [{string.Join(", ", path)}]")
    {
        Requirement = requirement;
        Path = path;
    }

    public Requirement Requirement { get; }

    public IReadOnlyList<uint> Path { get; }

    public static string DescribeRequirement(Requirement requirement) =>
        requirement switch
        {
            Requirement.MinLength => "fewer bytes, items or entries than required",
            Requirement.MaxLength => "more bytes, items or entries than allowed",
            Requirement.Minimum => "below the minimum",
            Requirement.Maximum => "above the maximum",
            _ => "doesn't match the pattern",
        };

    /// <summary>
    /// <paramref name="requirement"/> with the minimum or maximum <paramref name="bound"/> it names, such as "below the
    /// minimum of 1000".
    /// </summary>
    public static string DescribeBound(Requirement requirement, object bound) =>
        requirement switch
        {
            Requirement.MinLength => $"fewer bytes, items or entries than the {bound} required",
            Requirement.MaxLength => $"more bytes, items or entries than the {bound} allowed",
            Requirement.Minimum => $"below the minimum of {bound}",
            Requirement.Maximum => $"above the maximum of {bound}",
            _ => DescribeRequirement(requirement),
        };
}

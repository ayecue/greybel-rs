#nullable enable
using System;
using Typedef.Core.Validation;

namespace Typecast.Json.Errors;

/// <summary>A value that doesn't meet a requirement of its type.</summary>
public sealed class JsonValidationException : Exception
{
    public JsonValidationException(
        Requirement requirement,
        JsonLocation location,
        string description
    )
        : base($"{location}: {description}")
    {
        Requirement = requirement;
        Location = location;
    }

    public Requirement Requirement { get; }

    public JsonLocation Location { get; }
}

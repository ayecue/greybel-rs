#nullable enable
using System;
using System.Linq;
using Typecast.Binary.Errors;
using Typedef.Core.Validation;

namespace Duplex;

public sealed class ChannelException : Exception
{
    private ChannelException(
        ChannelExceptionKind kind,
        ErrorCode code,
        Violation? violation,
        string message
    )
        : base(message)
    {
        Kind = kind;
        Code = code;
        Violation = violation;
    }

    public ChannelExceptionKind Kind { get; }

    public ErrorCode Code { get; }

    public Violation? Violation { get; }

    public static ChannelException CreateRejection(ErrorCode code) =>
        new ChannelException(ChannelExceptionKind.Rejection, code, null, $"rejected as {code}");

    public static ChannelException CreateUnavailable() =>
        new ChannelException(
            ChannelExceptionKind.Unavailable,
            ErrorCode.UnsupportedVersion,
            null,
            "newer than the minor the connection speaks"
        );

    public static ChannelException CreateInvalid(Violation violation) =>
        new ChannelException(
            ChannelExceptionKind.Rejection,
            ErrorCode.Invalid,
            violation,
            $"a field breaks its requirement {violation.Requirement}"
        );

    /// <summary>
    /// The <see cref="ChannelException"/> of a value's validation or encoding error; any other error unchanged.
    /// </summary>
    public static Exception From(Exception error) =>
        error switch
        {
            ValidationException validation => CreateInvalid(
                new Violation(validation.Path.ToArray(), ToRequirement(validation.Requirement))
            ),
            EncodeException { Failure: EncodeFailure.Unavailable } => CreateUnavailable(),
            _ => error,
        };

    private static Requirement ToRequirement(Typedef.Core.Validation.Requirement requirement) =>
        requirement switch
        {
            Typedef.Core.Validation.Requirement.MinLength => Requirement.MinLength,
            Typedef.Core.Validation.Requirement.MaxLength => Requirement.MaxLength,
            Typedef.Core.Validation.Requirement.Minimum => Requirement.Minimum,
            Typedef.Core.Validation.Requirement.Maximum => Requirement.Maximum,
            _ => Requirement.Pattern,
        };

    public static ChannelException CreateChannelEnd(ErrorCode reason) =>
        new ChannelException(
            ChannelExceptionKind.ChannelEnd,
            reason,
            null,
            $"the channel closed as {reason}"
        );
}

public enum ChannelExceptionKind
{
    Rejection,

    Unavailable,

    ChannelEnd,
}

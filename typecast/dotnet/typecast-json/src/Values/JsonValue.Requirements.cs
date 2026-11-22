#nullable enable
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Numerics;
using System.Text;
using Typecast.Json.Read;
using Typedef.Core.Validation;

namespace Typecast.Json.Values;

public static partial class JsonValue
{
    /// <summary><paramref name="codec"/> with the values it reads checked against <c>min..=max</c> when the reader validates.</summary>
    public static IJsonCodec<T> CreateRangeCheck<T>(IJsonCodec<T> codec, T min, T max)
        where T : IComparable<T> =>
        new JsonCodec<T>(
            codec.Write,
            reader =>
            {
                var start = reader.BeginValue();
                var value = codec.Read(reader);

                if (reader.Validates)
                {
                    if (value.CompareTo(min) < 0)
                    {
                        throw reader.CreateValidationException(start, Requirement.Minimum, min);
                    }

                    if (value.CompareTo(max) > 0)
                    {
                        throw reader.CreateValidationException(start, Requirement.Maximum, max);
                    }
                }

                return value;
            }
        );

    /// <summary>
    /// <paramref name="codec"/> with the length of the values it reads checked against <c>min..=max</c>, and strings
    /// against <paramref name="pattern"/>, when the reader validates. A string's length counts its UTF-8 bytes.
    /// </summary>
    public static IJsonCodec<T> CreateLengthCheck<T>(
        IJsonCodec<T> codec,
        long min,
        long max,
        Pattern? pattern = null
    ) =>
        new JsonCodec<T>(
            codec.Write,
            reader =>
            {
                var start = reader.BeginValue();
                var value = codec.Read(reader);

                if (!reader.Validates)
                {
                    return value;
                }

                var length = Measure(value);

                if (length < min)
                {
                    throw reader.CreateValidationException(start, Requirement.MinLength, min);
                }

                if (length > max)
                {
                    throw reader.CreateValidationException(start, Requirement.MaxLength, max);
                }

                if (pattern != null && value is string text)
                {
                    var bytes = Utf8.GetBytes(text);

                    if (!pattern.Matches(bytes, 0, bytes.Length))
                    {
                        throw reader.CreateValidationException(start, Requirement.Pattern);
                    }
                }

                return value;
            }
        );

    private static long Measure<T>(T value) =>
        value switch
        {
            string text => Utf8.GetByteCount(text),
            byte[] bytes => bytes.Length,
            ICollection collection => collection.Count,
            _ => throw new ArgumentException("the value has no length", nameof(value)),
        };
}

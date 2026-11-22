#nullable enable
using System;
using System.Collections.Generic;
using System.Linq;
using Typecast.Json.Errors;
using Typecast.Json.Read;
using Typecast.Json.Write;
using Typedef.Core.Tags;

namespace Typecast.Json.Values;

/// <summary>
/// The codec of a generated enumeration: each member is a string of its text, its entry of <c>texts</c> or else its
/// name. Writers of a minor before the one that added a member fail for it.
/// </summary>
public sealed class JsonEnumeration<T> : IJsonCodec<T>, IJsonKeyCodec<T>
    where T : struct, Enum
{
    private readonly EnumType type;
    private readonly Func<T, uint> toValue;
    private readonly Func<uint, T> fromValue;
    private readonly IReadOnlyDictionary<uint, ushort> additions;
    private readonly IReadOnlyDictionary<uint, string> texts;
    private readonly Dictionary<string, uint> members;

    public JsonEnumeration(
        EnumType type,
        Func<T, uint> toValue,
        Func<uint, T> fromValue,
        IReadOnlyDictionary<uint, ushort>? additions = null,
        IReadOnlyDictionary<uint, string>? texts = null
    )
    {
        this.type = type;
        this.toValue = toValue;
        this.fromValue = fromValue;
        this.additions = additions ?? new Dictionary<uint, ushort>();
        this.texts = texts ?? new Dictionary<uint, string>();
        members = type.Members.ToDictionary(GetMemberText, member => member.Value);
    }

    public string GetText(T value)
    {
        var number = toValue(value);
        var member =
            type.Members.FirstOrDefault(candidate => candidate.Value == number)
            ?? throw new ArgumentOutOfRangeException(
                nameof(value),
                $"no member {number} of `{type.Name}`"
            );

        return GetMemberText(member);
    }

    public void Write(JsonWriter writer, T value)
    {
        if (additions.TryGetValue(toValue(value), out var since) && writer.Minor < since)
        {
            throw new JsonEncodeException(JsonEncodeFailure.Unavailable);
        }

        writer.WriteString(GetText(value));
    }

    public T Read(JsonReader reader) => ReadMember(reader.ReadString(), reader.Fail);

    public T ReadKey(JsonReader reader, string text) => ReadMember(text, reader.FailKey);

    private T ReadMember(string text, Func<string, JsonDecodeException> fail) =>
        members.TryGetValue(text, out var value)
            ? fromValue(value)
            : throw fail($"`{text}` isn't a member of `{type.Name}`");

    private string GetMemberText(MemberType member)
    {
        return texts.TryGetValue(member.Value, out var text) ? text : member.Name;
    }
}

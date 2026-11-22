#nullable enable
using System;
using System.Collections.Generic;
using System.Text;
using Typecast.Json.Errors;
using Typedef.Core.Validation;

namespace Typecast.Json.Read;

/// <summary>
/// Reads typedef values from a JSON document in one pass over its text, checking each token it reads or skips. Errors
/// report the path, line and column of the value that fails, or the first syntax error of a document that isn't JSON.
/// </summary>
public sealed class JsonReader
{
    public const ushort Newest = ushort.MaxValue;

    private static readonly UTF8Encoding Utf8 = new(false, true);

    private readonly JsonCursor cursor;
    private readonly JsonDecodeException? encodingFailure;
    private readonly JsonPath path = new();
    private int valueStart;
    private int keyStart;

    private JsonReader(
        string text,
        JsonDecodeException? encodingFailure,
        ushort minor,
        bool validates,
        bool rejectsUnknownFields
    )
    {
        cursor = new JsonCursor(text);
        this.encodingFailure = encodingFailure;
        Minor = minor;
        Validates = validates;
        RejectsUnknownFields = rejectsUnknownFields;
    }

    public ushort Minor { get; }

    public bool Validates { get; }

    /// <summary>
    /// Whether an object entry that isn't a field of its struct or variant, such as a misspelled one, fails instead of
    /// being skipped as a field of a newer minor.
    /// </summary>
    public bool RejectsUnknownFields { get; }

    /// <summary>A reader of the document <paramref name="text"/>.</summary>
    public static JsonReader Parse(
        string text,
        ushort minor = Newest,
        bool validates = false,
        bool rejectsUnknownFields = false
    ) => new(text, null, minor, validates, rejectsUnknownFields);

    /// <summary>A reader of the document <paramref name="bytes"/>; a document that isn't UTF-8 fails the first read.</summary>
    public static JsonReader Parse(
        byte[] bytes,
        ushort minor = Newest,
        bool validates = false,
        bool rejectsUnknownFields = false
    )
    {
        try
        {
            return new JsonReader(
                Utf8.GetString(bytes),
                null,
                minor,
                validates,
                rejectsUnknownFields
            );
        }
        catch (DecoderFallbackException)
        {
            var failure = new JsonDecodeException(
                "the input isn't UTF-8",
                new JsonLocation("", 1, 1)
            );

            return new JsonReader("", failure, minor, validates, rejectsUnknownFields);
        }
    }

    /// <summary>Reads the document's value with <paramref name="read"/> and fails when the document continues after it.</summary>
    public T ReadDocument<T>(Func<JsonReader, T> read)
    {
        var value = read(this);

        VerifyEnd();

        return value;
    }

    /// <exception cref="JsonDecodeException">The document continues after the value read.</exception>
    public void VerifyEnd()
    {
        if (encodingFailure != null)
        {
            throw encodingFailure;
        }

        cursor.VerifyEnd();
    }

    /// <summary>Moves to the start of the next value and returns its offset.</summary>
    /// <exception cref="JsonDecodeException">The document isn't UTF-8 or has no value at the reader.</exception>
    public int BeginValue()
    {
        if (encodingFailure != null)
        {
            throw encodingFailure;
        }

        cursor.SkipWhitespace();
        valueStart = cursor.Index;

        if (!cursor.IsValueStart())
        {
            throw cursor.FailValueStart();
        }

        return valueStart;
    }

    public bool IsNull()
    {
        BeginValue();

        return cursor.Current == 'n';
    }

    public void ReadNull()
    {
        BeginValue();
        RequireStart('n', "null");
        cursor.SkipKeyword("null");
    }

    public bool ReadBool()
    {
        BeginValue();

        switch (cursor.Current)
        {
            case 't':
                cursor.SkipKeyword("true");

                return true;
            case 'f':
                cursor.SkipKeyword("false");

                return false;
            default:
                throw FailType("a boolean");
        }
    }

    public string ReadString()
    {
        BeginValue();
        RequireStart('"', "a string");

        return ReadStringToken();
    }

    /// <summary>The text of a number.</summary>
    public string ReadNumber()
    {
        BeginValue();

        if (cursor.Current is not ('-' or (>= '0' and <= '9')))
        {
            throw FailType("a number");
        }

        var start = cursor.Index;

        cursor.SkipNumber();

        return cursor.Text.Substring(start, cursor.Index - start);
    }

    /// <summary>Moves into the array at the reader; <see cref="ReadNextItem"/> moves to each of its items.</summary>
    public JsonArrayScope BeginArray()
    {
        BeginValue();
        RequireStart('[', "an array");
        cursor.Enter();

        if (cursor.Current == ']')
        {
            cursor.Exit();

            return new JsonArrayScope(true);
        }

        path.PushIndex(0);

        return new JsonArrayScope(false);
    }

    /// <summary>Moves to the next item of <paramref name="scope"/> and returns whether there is one.</summary>
    public bool ReadNextItem(ref JsonArrayScope scope)
    {
        if (scope.IsDone)
        {
            return false;
        }

        if (scope.Count > 0 && cursor.EndEntry(']', "expected `,` or `]`"))
        {
            path.Pop();
            scope.IsDone = true;

            return false;
        }

        path.SetIndex(scope.Count);
        scope.Count++;

        return true;
    }

    /// <summary>Moves into the object at the reader; <see cref="ReadNextKey"/> moves to each of its entries.</summary>
    public JsonObjectScope BeginObject()
    {
        BeginValue();
        RequireStart('{', "an object");
        cursor.Enter();

        if (cursor.Current == '}')
        {
            cursor.Exit();

            return new JsonObjectScope(valueStart, true);
        }

        return new JsonObjectScope(valueStart, false);
    }

    /// <summary>
    /// Moves to the value of the next entry of <paramref name="scope"/> and returns whether there is one, with its key.
    /// An entry that isn't read is skipped with <see cref="SkipEntry"/>.
    /// </summary>
    public bool ReadNextKey(ref JsonObjectScope scope, out string key)
    {
        key = "";

        if (scope.IsDone)
        {
            return false;
        }

        if (scope.Count > 0)
        {
            path.Pop();

            if (cursor.EndEntry('}', "expected `,` or `}`"))
            {
                scope.IsDone = true;

                return false;
            }
        }

        cursor.BeginKey();
        keyStart = cursor.Index;
        key = ReadStringToken();
        cursor.ExpectColon();
        path.PushKey(key);
        scope.Count++;

        return true;
    }

    /// <summary>Skips the value of the entry <paramref name="key"/>, which isn't read; a key skipped twice fails.</summary>
    public void SkipEntry(ref JsonObjectScope scope, string key)
    {
        if (scope.SkipKeys?.Contains(key) == true)
        {
            throw FailDuplicateKey(key);
        }

        (scope.SkipKeys ??= new List<string>()).Add(key);
        Skip();
    }

    /// <summary>Skips the entries of the object at the reader.</summary>
    public void SkipObject()
    {
        var scope = BeginObject();

        while (ReadNextKey(ref scope, out var key))
        {
            SkipEntry(ref scope, key);
        }
    }

    /// <summary>Skips the value at the reader after checking it.</summary>
    public void Skip()
    {
        BeginValue();
        cursor.SkipValue();
    }

    /// <summary>The exception of the value read last, or the first syntax error of a document that isn't JSON.</summary>
    public JsonDecodeException Fail(string failure) => FailAt(valueStart, failure);

    /// <summary>The exception of the value starting at <paramref name="offset"/>, or the first syntax error of a document that isn't JSON.</summary>
    public JsonDecodeException FailAt(int offset, string failure) =>
        FindSyntaxError() ?? new JsonDecodeException(failure, Locate(offset));

    /// <summary>The exception of the key of the entry being read.</summary>
    public JsonDecodeException FailKey(string failure) => FailAt(keyStart, failure);

    /// <summary>The exception of a key that appears more than once.</summary>
    public JsonDecodeException FailDuplicateKey(string key) =>
        FailKey($"the key `{key}` appears more than once");

    /// <summary>The exception of the field <paramref name="key"/>, which an object starting at <paramref name="offset"/> requires.</summary>
    public JsonDecodeException FailMissingField(int offset, string key) =>
        FailAt(offset, $"the field `{key}` is missing");

    /// <summary>The exception of an entry that isn't a field of <paramref name="name"/>.</summary>
    public JsonDecodeException FailUnknownField(string key, string name) =>
        FailKey($"`{key}` isn't a field of `{name}`");

    /// <summary>The exception of the entry <paramref name="key"/> of a value of <paramref name="union"/>, which isn't one of its variants, at the entry's value.</summary>
    public JsonDecodeException FailUnknownVariant(string key, string union)
    {
        BeginValue();

        return Fail($"`{key}` isn't a variant of `{union}`");
    }

    /// <summary>The exception of a union value starting at <paramref name="offset"/> with another count of entries than one.</summary>
    public JsonDecodeException FailVariantCount(int offset) =>
        FailAt(
            offset,
            "a union value is an object with exactly one entry, named after its variant"
        );

    /// <summary>The offset of the key of the entry being read.</summary>
    public int GetKeyOffset() => keyStart;

    public Exception CreateValidationException(int offset, Requirement requirement) =>
        (Exception?)FindSyntaxError()
        ?? new JsonValidationException(
            requirement,
            Locate(offset),
            ValidationException.DescribeRequirement(requirement)
        );

    /// <summary>The exception of a requirement the value at <paramref name="offset"/> doesn't meet, with the bound the requirement names.</summary>
    public Exception CreateValidationException(int offset, Requirement requirement, object bound) =>
        (Exception?)FindSyntaxError()
        ?? new JsonValidationException(
            requirement,
            Locate(offset),
            ValidationException.DescribeBound(requirement, bound)
        );

    private JsonDecodeException? FindSyntaxError() =>
        encodingFailure ?? JsonCursor.FindSyntaxError(cursor.Text);

    private JsonLocation Locate(int offset) => cursor.Locate(path.ToString(), offset);

    private void RequireStart(char start, string target)
    {
        if (cursor.Current != start)
        {
            throw FailType(target);
        }
    }

    private JsonDecodeException FailType(string target)
    {
        var actual = cursor.Current switch
        {
            'n' => "null",
            't' or 'f' => "a boolean",
            '"' => "a string",
            '[' => "an array",
            '{' => "an object",
            _ => "a number",
        };

        return Fail($"expected {target}, not {actual}");
    }

    /// <summary>Reads the string at the reader, decoding its escapes.</summary>
    private string ReadStringToken()
    {
        var start = cursor.Index;
        var hasEscape = cursor.SkipString();
        var text = cursor.Text;

        if (!hasEscape)
        {
            return text.Substring(start + 1, cursor.Index - start - 2);
        }

        var value = new StringBuilder(cursor.Index - start);
        var end = cursor.Index - 1;
        var index = start + 1;

        while (index < end)
        {
            var escape = text.IndexOf('\\', index, end - index);
            var runEnd = escape < 0 ? end : escape;

            value.Append(text, index, runEnd - index);
            index = runEnd;

            if (escape >= 0)
            {
                index += AppendEscape(value, text, escape);
            }
        }

        return value.ToString();
    }

    /// <summary>Appends the character of the escape at <paramref name="index"/>, which the cursor checked, and returns its length.</summary>
    private static int AppendEscape(StringBuilder value, string text, int index)
    {
        switch (text[index + 1])
        {
            case 'b':
                value.Append('\b');

                return 2;
            case 'f':
                value.Append('\f');

                return 2;
            case 'n':
                value.Append('\n');

                return 2;
            case 'r':
                value.Append('\r');

                return 2;
            case 't':
                value.Append('\t');

                return 2;
            case 'u':
                var high = (char)Convert.ToInt32(text.Substring(index + 2, 4), 16);

                value.Append(high);

                if (!char.IsHighSurrogate(high))
                {
                    return 6;
                }

                value.Append((char)Convert.ToInt32(text.Substring(index + 8, 4), 16));

                return 12;
            default:
                value.Append(text[index + 1]);

                return 2;
        }
    }
}

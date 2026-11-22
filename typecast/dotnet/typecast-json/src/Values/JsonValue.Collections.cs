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
    /// <summary>The codec of string record keys without requirements.</summary>
    public static readonly JsonStringKey StringKey = new();

    public static IJsonCodec<T?> CreateNullableValue<T>(IJsonCodec<T> inner)
        where T : struct =>
        new JsonCodec<T?>(
            (writer, value) =>
            {
                if (value.HasValue)
                {
                    inner.Write(writer, value.Value);
                }
                else
                {
                    writer.WriteNull();
                }
            },
            reader => ReadNull(reader) ? null : inner.Read(reader)
        );

    public static IJsonCodec<T?> CreateNullableReference<T>(IJsonCodec<T> inner)
        where T : class =>
        new JsonCodec<T?>(
            (writer, value) =>
            {
                if (value != null)
                {
                    inner.Write(writer, value);
                }
                else
                {
                    writer.WriteNull();
                }
            },
            reader => ReadNull(reader) ? null : inner.Read(reader)
        );

    public static IJsonCodec<IReadOnlyList<T>> CreateList<T>(IJsonCodec<T> item) =>
        new JsonCodec<IReadOnlyList<T>>(
            (writer, value) =>
            {
                writer.BeginArray();

                foreach (var entry in value)
                {
                    item.Write(writer, entry);
                }

                writer.EndArray();
            },
            reader =>
            {
                var items = new List<T>();
                var array = reader.BeginArray();

                while (reader.ReadNextItem(ref array))
                {
                    items.Add(item.Read(reader));
                }

                return items;
            }
        );

    /// <summary>A record, written as an object with the text of each key.</summary>
    public static IJsonCodec<IReadOnlyDictionary<K, V>> CreateRecord<K, V>(
        IJsonKeyCodec<K> key,
        IJsonCodec<V> value
    )
        where K : notnull =>
        new JsonCodec<IReadOnlyDictionary<K, V>>(
            (writer, entries) =>
            {
                writer.BeginObject();

                foreach (var entry in entries)
                {
                    writer.WriteKey(key.GetText(entry.Key));
                    value.Write(writer, entry.Value);
                }

                writer.EndObject();
            },
            reader =>
            {
                var entries = new Dictionary<K, V>();
                var scope = reader.BeginObject();

                while (reader.ReadNextKey(ref scope, out var text))
                {
                    var entryKey = key.ReadKey(reader, text);

                    if (entries.ContainsKey(entryKey))
                    {
                        throw reader.FailDuplicateKey(text);
                    }

                    entries[entryKey] = value.Read(reader);
                }

                return entries;
            }
        );

    /// <summary>Moves over a <c>null</c> at the reader and returns whether there was one.</summary>
    private static bool ReadNull(JsonReader reader)
    {
        if (!reader.IsNull())
        {
            return false;
        }

        reader.ReadNull();

        return true;
    }
}

#nullable enable
using System.Collections.Generic;

namespace Typedef.Core.Overlays;

/// <summary>
/// The change an overlay makes to a record: its entries replace those of the same keys and add the others.
/// </summary>
public static class RecordMerge
{
    public static IReadOnlyDictionary<TKey, TValue> Apply<TKey, TValue>(
        IReadOnlyDictionary<TKey, TValue> original,
        IReadOnlyDictionary<TKey, TValue> changes
    )
        where TKey : notnull
    {
        var result = new Dictionary<TKey, TValue>(original);

        foreach (var (key, value) in changes)
        {
            result[key] = value;
        }

        return result;
    }
}

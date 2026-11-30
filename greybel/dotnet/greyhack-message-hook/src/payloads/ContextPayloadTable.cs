#nullable enable
using System.Collections.Generic;
using GreyHackMessageHook.SourceMaps;
using Typecast.Json.Values;

namespace GreyHackMessageHook.Payloads;

public static class ContextPayloadTable
{
    public static readonly PayloadCodec<IReadOnlyList<string>> Parameters = new(
        JsonValue.CreateList(JsonValue.String)
    );

    public static readonly PayloadCodec<IReadOnlyList<Breakpoint>> Breakpoints = new(
        JsonValue.CreateList(
            new JsonCodec<Breakpoint>((writer, item) => item.WriteJson(writer), Breakpoint.ReadJson)
        )
    );

    public static readonly PayloadCodec<LineMap> SourceMap = new(
        new JsonCodec<LineMap>((writer, item) => item.WriteJson(writer), LineMap.ReadJson)
    );

    /// <summary>Each variable's code form, keyed by name.</summary>
    public static readonly PayloadCodec<IReadOnlyDictionary<string, string>> States = new(
        JsonValue.CreateRecord(JsonValue.StringKey, JsonValue.String)
    );

    public static readonly PayloadCodec<IReadOnlyList<StackItem>> StackTrace = new(
        JsonValue.CreateList(
            new JsonCodec<StackItem>((writer, item) => item.WriteJson(writer), StackItem.ReadJson)
        )
    );

    public static readonly PayloadCodec<IReadOnlyList<DebugFrame>> Frames = new(
        JsonValue.CreateList(
            new JsonCodec<DebugFrame>((writer, item) => item.WriteJson(writer), DebugFrame.ReadJson)
        )
    );

    public static readonly PayloadCodec<IReadOnlyList<DebugEntry>> Entries = new(
        JsonValue.CreateList(
            new JsonCodec<DebugEntry>((writer, item) => item.WriteJson(writer), DebugEntry.ReadJson)
        )
    );

    public static readonly PayloadCodec<DebugValue> Value = new(
        new JsonCodec<DebugValue>((writer, item) => item.WriteJson(writer), DebugValue.ReadJson)
    );

    public static readonly PayloadCodec<IReadOnlyList<LineProfileEntry>> LineProfileEntries = new(
        JsonValue.CreateList(
            new JsonCodec<LineProfileEntry>(
                (writer, item) => item.WriteJson(writer),
                LineProfileEntry.ReadJson
            )
        )
    );

    public static readonly PayloadCodec<IReadOnlyList<ProfileEntry>> ProfileEntries = new(
        JsonValue.CreateList(
            new JsonCodec<ProfileEntry>(
                (writer, item) => item.WriteJson(writer),
                ProfileEntry.ReadJson
            )
        )
    );
}

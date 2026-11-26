#nullable enable
using System.Collections.Generic;
using GreyHackMessageHook.SourceMaps;
using Typecast.Json.Values;

namespace GreyHackMessageHook.Payloads;

/// <summary>The payloads of the context messages, as <c>schemas/message-hook</c> declares them.</summary>
public static class ContextPayloads
{
    /// <summary><c>CreateContextRpc.params</c>.</summary>
    public static readonly PayloadCodec<IReadOnlyList<string>> Parameters = new(
        JsonValue.CreateList(JsonValue.String)
    );

    /// <summary><c>CreateContextRpc.breakpoints</c> and <c>ContextSetBreakpointsRpc.breakpoints</c>.</summary>
    public static readonly PayloadCodec<IReadOnlyList<Breakpoint>> Breakpoints = new(
        JsonValue.CreateList(
            new JsonCodec<Breakpoint>((writer, item) => item.WriteJson(writer), Breakpoint.ReadJson)
        )
    );

    /// <summary><c>CreateContextRpc.source_map</c>.</summary>
    public static readonly PayloadCodec<LineMap> SourceMap = new(
        new JsonCodec<LineMap>((writer, item) => item.WriteJson(writer), LineMap.ReadJson)
    );

    /// <summary><c>ContextRuntimeStateClientRpc.states</c>: the code form of each variable, by its name.</summary>
    public static readonly PayloadCodec<IReadOnlyDictionary<string, string>> States = new(
        JsonValue.CreateRecord(JsonValue.StringKey, JsonValue.String)
    );

    /// <summary><c>ContextRuntimeStateClientRpc.stacktrace</c>.</summary>
    public static readonly PayloadCodec<IReadOnlyList<StackItem>> StackTrace = new(
        JsonValue.CreateList(
            new JsonCodec<StackItem>((writer, item) => item.WriteJson(writer), StackItem.ReadJson)
        )
    );

    /// <summary><c>ContextBreakpointRpc.frames</c>.</summary>
    public static readonly PayloadCodec<IReadOnlyList<DebugFrame>> Frames = new(
        JsonValue.CreateList(
            new JsonCodec<DebugFrame>((writer, item) => item.WriteJson(writer), DebugFrame.ReadJson)
        )
    );

    /// <summary><c>ContextBreakpointRpc.globals</c>.</summary>
    public static readonly PayloadCodec<IReadOnlyList<DebugEntry>> Entries = new(
        JsonValue.CreateList(
            new JsonCodec<DebugEntry>((writer, item) => item.WriteJson(writer), DebugEntry.ReadJson)
        )
    );

    /// <summary><c>ContextEvaluatedRpc.value</c>.</summary>
    public static readonly PayloadCodec<DebugValue> Value = new(
        new JsonCodec<DebugValue>((writer, item) => item.WriteJson(writer), DebugValue.ReadJson)
    );
}

using System;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol;
using NetworkMessages;
using UnityEngine;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Executes terminal extension command lines on the player's client before Grey Hack shows their print. A pid
    /// gets a session with its first command line; from then on the session shows all of its prints, so text and
    /// commands retain their order.
    /// </summary>
    public static class TerminalExtensionHost
    {
        private const float LayoutTimeout = 2f;
        private const int OutputTruncationLength = 160000;

        private static readonly ConcurrentDictionary<int, TerminalSession> Sessions =
            new ConcurrentDictionary<int, TerminalSession>();
        private static readonly TerminalFeatureMap FeatureMap = new TerminalFeatureMap(() =>
            Plugin.IsFeatureEnabled(FeatureList.TerminalExtension)
        );

        /// <summary>True when the extension shows the print instead of the game; called on the network reader thread.</summary>
        public static bool ProcessPrint(PrintSentClientRpc print, PlayerClient playerClient)
        {
            int pid = print.WindowPid;
            if (!FeatureMap.IsEnabled(pid))
            {
                return false;
            }
            ContextTerminal context = ContextRegistry.GetContextByPid(pid)?.Terminal;
            bool measure = context != null && context.HasCapture();
            TerminalPrint terminalPrint = TerminalPrint.Read(print);
            long decodeStart = measure ? Stopwatch.GetTimestamp() : 0;
            bool hasSession = Sessions.TryGetValue(pid, out TerminalSession session);
            if (!hasSession && !TerminalOutput.HasCommandLine(terminalPrint.Text))
            {
                return false;
            }

            TerminalOutput output = terminalPrint.GetOutput(measure);
            if (!hasSession && !output.HasCommandLines)
            {
                return false;
            }
            if (!hasSession)
            {
                session = Sessions.GetOrAdd(pid, _ => CreateSession(pid, playerClient));
            }

            long decodeMicroseconds = measure
                ? (Stopwatch.GetTimestamp() - decodeStart) * 1000000L / Stopwatch.Frequency
                : 0;
            bool replace = print.ReplaceText;
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                session.EnqueueShow(
                    Show(
                        session,
                        output,
                        replace,
                        pid,
                        measure,
                        decodeMicroseconds,
                        terminalPrint.Text.Length >= OutputTruncationLength
                    )
                )
            );
            return true;
        }

        public static bool HasSession(int pid)
        {
            return Sessions.ContainsKey(pid);
        }

        public static bool IsKeyCaptureActive(int pid)
        {
            return Sessions.TryGetValue(pid, out TerminalSession session)
                && session.IsKeyCaptureActive();
        }

        public static bool CaptureKey(int pid, string key)
        {
            if (!Sessions.TryGetValue(pid, out TerminalSession session) || !session.CaptureKey(key))
            {
                return false;
            }

            TryRespondToSnapshotRequest(pid, session);
            return true;
        }

        public static void EnqueueKeyCapture(int pid, string key)
        {
            ThreadingHelper.Instance.StartSyncInvoke(() => CaptureKey(pid, key));
        }

        public static void ProcessClear(int pid)
        {
            if (!HasSession(pid))
            {
                return;
            }
            ThreadingHelper.Instance.StartSyncInvoke(() =>
            {
                if (Sessions.TryGetValue(pid, out TerminalSession session))
                {
                    session.ClearLines();
                }
            });
        }

        public static void Remove(int pid)
        {
            FeatureMap.Remove(pid);
            if (Sessions.TryRemove(pid, out TerminalSession session))
            {
                session.Dispose();
            }
        }

        public static void Clear()
        {
            FeatureMap.Clear();
            foreach (int pid in Sessions.Keys)
            {
                Remove(pid);
            }
        }

        private static TerminalSession CreateSession(int pid, PlayerClient playerClient)
        {
            return new TerminalSession(() =>
            {
                var terminal = playerClient.player.GetVentana(pid) as Terminal;
                ContextTerminal context = ContextRegistry.GetContextByPid(pid)?.Terminal;
                var displays = new List<ITerminalDisplay>(2);
                if (terminal != null || context == null)
                {
                    displays.Add(
                        new PlayerTerminal(pid, playerClient, terminal, () => Remove(pid))
                    );
                }
                if (context != null)
                {
                    displays.Add(context);
                }
                return displays;
            });
        }

        private static IEnumerator Show(
            TerminalSession session,
            TerminalOutput output,
            bool replace,
            int pid,
            bool measure,
            long decodeMicroseconds,
            bool isOutputTruncated
        )
        {
            session.StartBatch(HasLayoutChange(output));
            if (isOutputTruncated)
            {
                session.RecordTruncation();
                TryRespondToSnapshotRequest(pid, session);
            }

            long extensionMicroseconds = decodeMicroseconds;
            if (replace && output.Segments[0].Command != null)
            {
                session.AddText("", true);
                replace = false;
            }
            foreach (TerminalSegment segment in output.Segments)
            {
                if (segment.Command == null)
                {
                    session.AddText(segment.Text, replace);
                    replace = false;
                    continue;
                }
                if (segment.Command is Command.Size || segment.Command is Command.TextSize)
                {
                    float deadline = Time.realtimeSinceStartup + LayoutTimeout;
                    while (session.IsMaximizationPending() && Time.realtimeSinceStartup < deadline)
                    {
                        yield return null;
                    }
                    Canvas.ForceUpdateCanvases();
                }
                long commandStart = measure ? Stopwatch.GetTimestamp() : 0;
                try
                {
                    Execute(session, segment.Command, pid);
                }
                catch (TerminalCommandException error)
                {
                    string message = CommandLine.DescribeFailure(
                        segment.Index,
                        segment.Command,
                        error
                    );
                    session.RecordFailure(segment.Command, message);
                    session.AddText(message, false);
                    TryRespondToSnapshotRequest(pid, session);
                }
                if (
                    segment.Command is Command.Resize
                    || segment.Command is Command.Maximize
                    || segment.Command is Command.Restore
                    || segment.Command is Command.Dock
                )
                {
                    TryRespondToSnapshotRequest(pid, session);
                }
                if (measure)
                {
                    extensionMicroseconds +=
                        (Stopwatch.GetTimestamp() - commandStart) * 1000000L / Stopwatch.Frequency;
                }
            }
            if (session.HasSnapshotRequest())
            {
                float deadline = Time.realtimeSinceStartup + LayoutTimeout;
                while (session.IsMaximizationPending() && Time.realtimeSinceStartup < deadline)
                {
                    yield return null;
                }
            }
            session.FinishBatch();
            TryRespondToSnapshotRequest(pid, session);
            if (measure)
            {
                ContextRegistry
                    .GetContextByPid(pid)
                    ?.Terminal.PublishExtensionTime(
                        extensionMicroseconds,
                        output.CommandCharacterCount,
                        output.PresentCount
                    );
            }
        }

        private static bool HasLayoutChange(TerminalOutput output)
        {
            foreach (TerminalSegment segment in output.Segments)
            {
                if (
                    segment.Command is Command.Resize
                    || segment.Command is Command.Maximize
                    || segment.Command is Command.Restore
                    || segment.Command is Command.Dock
                )
                {
                    return true;
                }
            }
            return false;
        }

        private static void Execute(TerminalSession session, Command command, int pid)
        {
            switch (command)
            {
                case Command.Hello hello:
                    Respond(session, pid, new Response.Version(hello.Request, CommandLine.Version));
                    break;
                case Command.Size size:
                    Respond(session, pid, CreateSize(size.Request, session.GetSize()));
                    break;
                case Command.TextSize textSize:
                    Respond(session, pid, CreateSize(textSize.Request, session.GetTextSize()));
                    break;
                default:
                    session.Execute(command);
                    break;
            }
        }

        private static Response.Size CreateSize(uint request, Vector2Int size)
        {
            return new Response.Size(request, (uint)Math.Max(0, size.x), (uint)Math.Max(0, size.y));
        }

        private static void TryRespondToSnapshotRequest(int pid, TerminalSession session)
        {
            Response.Snapshot snapshot = session.CreateSnapshot();
            if (snapshot != null)
            {
                SendInput(pid, CommandLine.WriteResponse(snapshot));
            }
        }

        private static void Respond(TerminalSession session, int pid, Response response)
        {
            SendInput(pid, CommandLine.WriteResponse(response));
            if (!session.IsKeyCaptureActive())
            {
                SendInput(pid, "");
            }
        }

        private static void SendInput(int pid, string text)
        {
            Proxy
                .GetPlayerClient()
                ?.SendData(
                    new MessageServer(IdServer.InputUserServerRpc, StringCompressor.Zip(text), pid)
                );
        }
    }
}

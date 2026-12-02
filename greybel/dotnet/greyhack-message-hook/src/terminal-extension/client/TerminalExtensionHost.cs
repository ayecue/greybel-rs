using System;
using System.Collections;
using System.Collections.Concurrent;
using System.Collections.Generic;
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
        private const float SizeRequestTimeout = 2f;

        private static readonly ConcurrentDictionary<int, TerminalSession> Sessions =
            new ConcurrentDictionary<int, TerminalSession>();

        /// <summary>True when the extension shows the print instead of the game; called on the network reader thread.</summary>
        public static bool ProcessPrint(PrintSentClientRpc print, PlayerClient playerClient)
        {
            int pid = print.WindowPid;
            TerminalPrint terminalPrint = TerminalPrint.Read(print);
            if (!Sessions.TryGetValue(pid, out TerminalSession session))
            {
                if (
                    !TerminalOutput.HasCommandLine(terminalPrint.Text)
                    || !terminalPrint.GetOutput().HasCommandLines
                )
                {
                    return false;
                }
                session = Sessions.GetOrAdd(pid, _ => CreateSession(pid, playerClient));
            }

            TerminalOutput output = terminalPrint.GetOutput();
            bool replace = print.ReplaceText;
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                session.EnqueueShow(Show(session, output, replace, pid))
            );
            return true;
        }

        public static bool HasSession(int pid)
        {
            return Sessions.ContainsKey(pid);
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
            if (Sessions.TryRemove(pid, out TerminalSession session))
            {
                session.Dispose();
            }
        }

        public static void Clear()
        {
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
            int pid
        )
        {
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
                    float deadline = Time.realtimeSinceStartup + SizeRequestTimeout;
                    while (session.IsMaximizationPending() && Time.realtimeSinceStartup < deadline)
                    {
                        yield return null;
                    }
                    Canvas.ForceUpdateCanvases();
                }
                try
                {
                    Execute(session, segment.Command, pid);
                }
                catch (TerminalCommandException error)
                {
                    session.AddText(
                        CommandLine.DescribeFailure(segment.Index, segment.Command, error),
                        false
                    );
                }
            }
        }

        private static void Execute(TerminalSession session, Command command, int pid)
        {
            switch (command)
            {
                case Command.Hello hello:
                    Respond(pid, new Response.Version(hello.Request, CommandLine.Version));
                    break;
                case Command.Size size:
                    Respond(pid, CreateSize(size.Request, session.GetSize()));
                    break;
                case Command.TextSize textSize:
                    Respond(pid, CreateSize(textSize.Request, session.GetTextSize()));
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

        /// <summary>Sends the response as input text, then an empty input as a released key does.</summary>
        private static void Respond(int pid, Response response)
        {
            SendInput(pid, CommandLine.WriteResponse(response));
            SendInput(pid, "");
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

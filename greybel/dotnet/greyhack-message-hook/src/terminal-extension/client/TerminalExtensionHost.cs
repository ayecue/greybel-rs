using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol;
using NetworkMessages;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The terminal extension's sessions by terminal pid, and the network reader thread's entry points, which pass
    /// prints, request prompts and input keys to them on Unity's main thread. A pid gets a session with its first
    /// command line or request; from then on the session shows all of its prints, so text and commands retain their
    /// order.
    /// </summary>
    public static class TerminalExtensionHost
    {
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
            string remainder = RejectedResponseFilter.Remove(terminalPrint.Text);
            if (remainder != null)
            {
                ShowRemainder(print, playerClient, remainder);
                return true;
            }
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
            bool isTruncated = terminalPrint.Text.Length >= OutputTruncationLength;
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                session.QueueOutput(output, replace, measure, decodeMicroseconds, isTruncated)
            );
            return true;
        }

        /// <summary>
        /// True when the hook responds to the <c>user_input</c> prompt instead of the game showing it: its text carries a
        /// request line. A prompt without one ends the session's registration. Called on the network reader thread.
        /// </summary>
        public static bool ProcessPrompt(InputSentClientRpc input, PlayerClient playerClient)
        {
            int pid = input.WindowPid;
            if (!FeatureMap.IsEnabled(pid))
            {
                return false;
            }
            string line = CommandLine.FindPromptLine(StringCompressor.Unzip(input.ZipOutput));
            if (line == null)
            {
                EndRegistration(pid);
                return false;
            }

            TerminalSession session = Sessions.GetOrAdd(pid, _ => CreateSession(pid, playerClient));
            session.OpenRequest();
            ThreadingHelper.Instance.StartSyncInvoke(() => session.QueueRequest(line));
            return true;
        }

        /// <summary>
        /// True when a key the runtime sends as input goes into the session's snapshots instead of the server; called on
        /// the network thread.
        /// </summary>
        public static bool ProcessInputKey(int pid, string text)
        {
            TerminalSession session = FindSession(pid);
            if (session == null || !session.IsTypingBlocked())
            {
                return false;
            }
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                session.Keyboard.ReadInputKey(text, TerminalClock.Milliseconds)
            );
            return true;
        }

        /// <summary>The program ended or showed a prompt without a request; may be called on any thread.</summary>
        public static void EndRegistration(int pid)
        {
            TerminalSession session = FindSession(pid);
            if (session == null)
            {
                return;
            }
            session.StopSnapshots();
            ThreadingHelper.Instance.StartSyncInvoke(session.QueueEndRegistration);
        }

        public static void ProcessClear(int pid)
        {
            if (!Sessions.ContainsKey(pid))
            {
                return;
            }
            ThreadingHelper.Instance.StartSyncInvoke(() => FindSession(pid)?.ClearLines());
        }

        /// <summary>The session of terminal <paramref name="pid"/>, or null.</summary>
        public static TerminalSession FindSession(int pid)
        {
            return Sessions.TryGetValue(pid, out TerminalSession session) ? session : null;
        }

        public static bool HasSession(int pid)
        {
            return Sessions.ContainsKey(pid);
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

        /// <summary>A print without its rejected responses goes through the extension or the game.</summary>
        private static void ShowRemainder(
            PrintSentClientRpc print,
            PlayerClient playerClient,
            string remainder
        )
        {
            if (remainder.Length == 0)
            {
                return;
            }
            byte[] zipOutput = StringCompressor.Zip(remainder);
            if (
                ProcessPrint(
                    new PrintSentClientRpc(zipOutput, print.ReplaceText, print.WindowPid),
                    playerClient
                )
            )
            {
                return;
            }
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                GamePrint.Show(playerClient, zipOutput, print.ReplaceText, print.WindowPid)
            );
        }

        private static TerminalSession CreateSession(int pid, PlayerClient playerClient)
        {
            return new TerminalSession(
                pid,
                () =>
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
                }
            );
        }
    }
}

using System.Collections.Concurrent;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol;
using NetworkMessages;

namespace GreyHackMessageHook.TerminalExtension
{
    public delegate void HiddenPromptHandler(string line);

    /// <summary>
    /// Terminals whose <c>user_input</c> prompts with a request line the hook responds to without showing them, as it does
    /// for terminal extension requests, besides the terminal extension's sessions: the deploy script's terminal. Its
    /// player's typing goes nowhere while it is registered.
    /// </summary>
    public static class HiddenPromptTable
    {
        private static readonly ConcurrentDictionary<int, HiddenPromptHandler> Handlers =
            new ConcurrentDictionary<int, HiddenPromptHandler>();

        public static void Register(int pid, HiddenPromptHandler handler)
        {
            Handlers[pid] = handler;
        }

        public static void Remove(int pid)
        {
            Handlers.TryRemove(pid, out _);
        }

        public static bool IsRegistered(int pid)
        {
            return Handlers.ContainsKey(pid);
        }

        /// <summary>
        /// True when a registered terminal's prompt carries a request line, which goes to its handler instead of the
        /// game; called on the network reader thread.
        /// </summary>
        public static bool Process(InputSentClientRpc input)
        {
            if (!Handlers.TryGetValue(input.WindowPid, out HiddenPromptHandler handler))
            {
                return false;
            }
            string line = CommandLine.FindPromptLine(StringCompressor.Unzip(input.ZipOutput));
            if (line == null)
            {
                return false;
            }
            handler(line);
            return true;
        }

        /// <summary>Sends <paramref name="text"/> as the input of the program in terminal <paramref name="pid"/>.</summary>
        public static void SendInput(int pid, string text)
        {
            Proxy
                .GetPlayerClient()
                ?.SendData(
                    new MessageServer(IdServer.InputUserServerRpc, StringCompressor.Zip(text), pid)
                );
        }
    }
}

using System.Collections.Concurrent;
using System.Threading;
using System.Threading.Tasks;
using GreyHackMessageHook.Protocol;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Deploy sessions: Greybel's deploy script runs in a terminal of the player's computer, as a program the player
    /// runs, and writes builds, imports and assets on the game's server. The hook only relays: the script's hidden
    /// prompts and its progress lines go to Greybel, Greybel's inputs to the script.
    /// </summary>
    public static class DeployRegistry
    {
        /// <summary>A session opens windows only after the previous session closes its own.</summary>
        private static readonly SemaphoreSlim RunGate = new SemaphoreSlim(1, 1);

        private static readonly ConcurrentDictionary<string, DeploySession> Sessions =
            new ConcurrentDictionary<string, DeploySession>();

        private static readonly ConcurrentDictionary<int, DeploySession> SessionsByPid =
            new ConcurrentDictionary<int, DeploySession>();

        public static void Start(string id, string script, PlayerClient client)
        {
            var session = new DeploySession(id, script, client);

            if (!Sessions.TryAdd(id, session))
            {
                Proxy.Publish(
                    new DeployFinishedRpc(id, "The deploy session already runs", new byte[0])
                );
                return;
            }

            Task.Run(async () =>
            {
                await RunGate.WaitAsync();
                try
                {
                    await session.Run();
                }
                finally
                {
                    RunGate.Release();
                    Sessions.TryRemove(id, out _);
                }
            });
        }

        public static void ReceiveInput(string id, string input)
        {
            if (Sessions.TryGetValue(id, out DeploySession session))
            {
                session.SendInput(input);
            }
        }

        /// <summary>An unknown session ended already.</summary>
        public static void Dispose(string id)
        {
            if (Sessions.TryGetValue(id, out DeploySession session))
            {
                session.Stop();
            }
        }

        /// <summary>
        /// True when the print belongs to a deploy script: its progress lines go to Greybel, its other lines to the
        /// game. Called on the network reader thread.
        /// </summary>
        public static bool ProcessPrint(PrintSentClientRpc print, PlayerClient playerClient)
        {
            return SessionsByPid.TryGetValue(print.WindowPid, out DeploySession session)
                && session.ProcessPrint(print, playerClient);
        }

        internal static void AddTerminal(int pid, DeploySession session)
        {
            SessionsByPid[pid] = session;
        }

        internal static void RemoveTerminal(int pid)
        {
            SessionsByPid.TryRemove(pid, out _);
        }
    }
}

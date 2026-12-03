using System;
using System.Collections.Concurrent;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class TerminalFeatureMap
    {
        private readonly ConcurrentDictionary<int, bool> states =
            new ConcurrentDictionary<int, bool>();
        private readonly Func<bool> read;

        public TerminalFeatureMap(Func<bool> read)
        {
            this.read = read;
        }

        public bool IsEnabled(int pid)
        {
            return states.GetOrAdd(pid, _ => read());
        }

        public void Remove(int pid)
        {
            states.TryRemove(pid, out bool _);
        }

        public void Clear()
        {
            states.Clear();
        }
    }
}

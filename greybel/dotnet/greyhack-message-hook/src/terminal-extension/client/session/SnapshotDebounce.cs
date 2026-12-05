namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Decides when a snapshot goes to the program's input, since each one is a message to the game's server: after
    /// <see cref="Quiet"/> milliseconds without a further change, or <see cref="Limit"/> milliseconds after the first
    /// change it carries, whichever comes first. Times are milliseconds on the terminal's clock.
    /// </summary>
    public sealed class SnapshotDebounce
    {
        public const uint Quiet = 20;
        public const uint Limit = 100;

        private uint changeCount;
        private TerminalState? state;
        private uint? firstChange;
        private uint lastChange;

        /// <summary>
        /// Notes a change in <paramref name="changeCount"/> or <paramref name="state"/> since the previous call, and
        /// returns whether a snapshot that <paramref name="hasPush"/> says is due goes out now.
        /// </summary>
        public bool IsDue(uint changeCount, TerminalState state, bool hasPush, uint time)
        {
            if (changeCount != this.changeCount || !this.state.Equals(state))
            {
                this.changeCount = changeCount;
                this.state = state;
                lastChange = time;
                firstChange ??= time;
            }
            if (!hasPush)
            {
                firstChange = null;
                return false;
            }
            firstChange ??= time;
            return unchecked(time - lastChange) >= Quiet
                || unchecked(time - firstChange.Value) >= Limit;
        }

        /// <summary>A snapshot went out: the next change starts a new wait.</summary>
        public void Reset()
        {
            firstChange = null;
        }
    }
}

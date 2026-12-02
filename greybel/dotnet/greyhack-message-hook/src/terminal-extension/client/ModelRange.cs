namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>A range of the terminal's line models.</summary>
    public readonly struct ModelRange
    {
        public readonly int Start;
        public readonly int Count;

        public ModelRange(int start, int count)
        {
            Start = start;
            Count = count;
        }
    }
}

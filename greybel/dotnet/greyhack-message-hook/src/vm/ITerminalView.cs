using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook
{
    /// <summary>Receives a windowless program's terminal output, as <see cref="ContextTerminal"/> records it.</summary>
    public interface ITerminalView
    {
        void AddText(string text, bool replace);

        void ClearScreen();

        void RemoveLines(int count);

        void ReplaceLine(int index, string text);

        void ShowRegion(RegionFrame frame);

        void SetScrollLock(bool lockScroll);

        /// <summary>The terminal ended with its program; no output follows.</summary>
        void Detach();
    }
}

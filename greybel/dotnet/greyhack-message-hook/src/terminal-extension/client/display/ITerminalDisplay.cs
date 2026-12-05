using UnityEngine;

namespace GreyHackMessageHook.TerminalExtension
{
    public interface ITerminalDisplay
    {
        void AddText(string text, bool replace);

        void RemoveLines(int count);

        void ReplaceLine(int index, string text);

        void ClearLines();

        void SetScrollLock(bool lockScroll);

        void ShowRegion(RegionFrame frame, bool hasNewFrame);

        /// <summary>The size of the text area and the canvas region together in UI pixels; zero when unknown.</summary>
        Vector2Int GetSize();

        /// <summary>The size left for text beside the canvas region in UI pixels; zero when unknown.</summary>
        Vector2Int GetTextSize();

        void Resize(int width, int height);

        void SetMaximization(bool maximize);

        bool IsMaximizationPending();

        void Move(int x, int y);

        void SetTitle(string text);

        /// <summary>Removes what the terminal extension added; the terminal itself stays.</summary>
        void Release();
    }
}

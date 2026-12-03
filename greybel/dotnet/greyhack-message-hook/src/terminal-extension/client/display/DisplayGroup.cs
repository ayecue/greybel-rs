using System;
using System.Collections.Generic;
using UnityEngine;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The displays of one terminal: the player's terminal window, a program context's mirror, or both. They are found on
    /// Unity's main thread at their first use, since the session is created on the network thread.
    /// </summary>
    public sealed class DisplayGroup
    {
        private readonly Func<List<ITerminalDisplay>> find;
        private List<ITerminalDisplay> displays;

        public DisplayGroup(Func<List<ITerminalDisplay>> find)
        {
            this.find = find;
        }

        public void Apply(Action<ITerminalDisplay> action)
        {
            foreach (ITerminalDisplay display in Get())
            {
                action(display);
            }
        }

        /// <summary>The window's size in UI pixels, from the first display that knows it; zero when none does.</summary>
        public Vector2Int GetSize()
        {
            return Find(display => display.GetSize());
        }

        /// <summary>The text area's size in UI pixels, from the first display that knows it; zero when none does.</summary>
        public Vector2Int GetTextSize()
        {
            return Find(display => display.GetTextSize());
        }

        public bool IsMaximizationPending()
        {
            foreach (ITerminalDisplay display in Get())
            {
                if (display.IsMaximizationPending())
                {
                    return true;
                }
            }
            return false;
        }

        /// <summary>Removes what the extension added to displays found so far.</summary>
        public void Release()
        {
            if (displays == null)
            {
                return;
            }
            foreach (ITerminalDisplay display in displays)
            {
                display.Release();
            }
        }

        private List<ITerminalDisplay> Get()
        {
            return displays ??= find();
        }

        private Vector2Int Find(Func<ITerminalDisplay, Vector2Int> measure)
        {
            foreach (ITerminalDisplay display in Get())
            {
                Vector2Int size = measure(display);
                if (size != Vector2Int.zero)
                {
                    return size;
                }
            }
            return Vector2Int.zero;
        }
    }
}

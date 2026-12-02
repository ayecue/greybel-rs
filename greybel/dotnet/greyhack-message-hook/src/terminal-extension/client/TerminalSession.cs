using System.Collections.Generic;
using UnityEngine;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The terminal extension state of one program pid and the displays that show it. A session exists from the
    /// network thread on, so later prints of its pid queue behind it; its displays are found on Unity's main thread.
    /// </summary>
    public sealed class TerminalSession
    {
        private readonly System.Func<List<ITerminalDisplay>> findDisplays;
        private readonly CanvasLayer layer = new CanvasLayer();
        private List<ITerminalDisplay> displays;

        public TerminalSession(System.Func<List<ITerminalDisplay>> findDisplays)
        {
            this.findDisplays = findDisplays;
        }

        public void AddText(string text, bool replace)
        {
            foreach (ITerminalDisplay display in GetDisplays())
            {
                display.AddText(text, replace);
            }
        }

        public Vector2Int GetSize()
        {
            return FindSize(display => display.GetSize());
        }

        public Vector2Int GetTextSize()
        {
            return FindSize(display => display.GetTextSize());
        }

        /// <exception cref="CommandException">The command can't be executed.</exception>
        public void Execute(Command command)
        {
            switch (command)
            {
                case Command.Resize resize:
                    Apply(display => display.Resize(ToInt(resize.Width), ToInt(resize.Height)));
                    break;
                case Command.Maximize _:
                    Apply(display => display.SetMaximized(true));
                    break;
                case Command.Restore _:
                    Apply(display => display.SetMaximized(false));
                    break;
                case Command.Move move:
                    Apply(display => display.Move(move.X, move.Y));
                    break;
                case Command.Title title:
                    Apply(display => display.SetTitle(title.Text));
                    break;
                case Command.RemoveLines remove:
                    Apply(display => display.RemoveLines(ToInt(remove.Count)));
                    break;
                case Command.ReplaceLine replace:
                    Apply(display => display.ReplaceLine(ToInt(replace.Index), replace.Text));
                    break;
                case Command.ScrollLock scroll:
                    Apply(display => display.SetScrollLock(scroll.IsLocked));
                    break;
                default:
                    if (layer.Apply(command))
                    {
                        CanvasScene scene = layer.GetScene();
                        Apply(display => display.ShowScene(scene));
                    }
                    break;
            }
        }

        public void ClearLines()
        {
            Apply(display => display.ClearLines());
        }

        public void Dispose()
        {
            layer.Clear();
            if (displays == null)
            {
                return;
            }
            foreach (ITerminalDisplay display in displays)
            {
                display.Release();
            }
        }

        private Vector2Int FindSize(System.Func<ITerminalDisplay, Vector2Int> measure)
        {
            foreach (ITerminalDisplay display in GetDisplays())
            {
                Vector2Int size = measure(display);
                if (size != Vector2Int.zero)
                {
                    return size;
                }
            }
            return Vector2Int.zero;
        }

        private static int ToInt(uint value)
        {
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }

        private List<ITerminalDisplay> GetDisplays()
        {
            return displays ??= findDisplays();
        }

        private void Apply(System.Action<ITerminalDisplay> action)
        {
            foreach (ITerminalDisplay display in GetDisplays())
            {
                action(display);
            }
        }
    }
}

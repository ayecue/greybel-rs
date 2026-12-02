using System.Collections;
using System.Collections.Generic;
using BepInEx;
using UnityEngine;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Created on the network thread so prints queue in order; displays are resolved on Unity's main thread.</summary>
    public sealed class TerminalSession
    {
        private readonly System.Func<List<ITerminalDisplay>> findDisplays;
        private readonly CanvasLayer layer = new CanvasLayer();
        private readonly Queue<IEnumerator> showQueue = new Queue<IEnumerator>();
        private List<ITerminalDisplay> displays;
        private bool showActive;

        public TerminalSession(System.Func<List<ITerminalDisplay>> findDisplays)
        {
            this.findDisplays = findDisplays;
        }

        public void EnqueueShow(IEnumerator show)
        {
            showQueue.Enqueue(show);
            if (showActive)
            {
                return;
            }
            showActive = true;
            ThreadingHelper.Instance.StartCoroutine(DrainShowQueue());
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

        public bool IsMaximizationPending()
        {
            foreach (ITerminalDisplay display in GetDisplays())
            {
                if (display.IsMaximizationPending())
                {
                    return true;
                }
            }
            return false;
        }

        public void Execute(Command command)
        {
            switch (command)
            {
                case Command.Resize resize:
                    Apply(display => display.Resize(ToInt(resize.Width), ToInt(resize.Height)));
                    break;
                case Command.Maximize _:
                    Apply(display => display.SetMaximization(true));
                    break;
                case Command.Restore _:
                    Apply(display => display.SetMaximization(false));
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

        private IEnumerator DrainShowQueue()
        {
            while (showQueue.Count > 0)
            {
                IEnumerator show = showQueue.Dequeue();
                // Stepping each show directly, not as a nested coroutine, runs a print that never waits within
                // the frame it arrives in.
                while (show.MoveNext())
                {
                    yield return show.Current;
                }
            }
            showActive = false;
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

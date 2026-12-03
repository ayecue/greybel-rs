using System;
using GreyHackMessageHook.Game;
using NetworkMessages;
using TerminalPoolSystem;
using TMPro;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Text goes through the game's own print handling; without a window the game still receives the text and the
    /// other commands do nothing. The canvas region is a sibling of the text list ("Scroll View", stretched over
    /// its parent with zero offsets), which shrinks by the region's height.
    /// </summary>
    public sealed class PlayerTerminal : ITerminalDisplay
    {
        private readonly int pid;
        private readonly PlayerClient playerClient;
        private readonly Terminal terminal;
        private readonly TerminalListAdapter adapter;
        private readonly uDialog dialog;
        private readonly TerminalLineTable lines;
        private readonly Action close;
        private CanvasOverlay overlay;
        private CanvasRegionBar regionBar;
        private CanvasScene scene = CanvasScene.Empty;
        private bool hasScrollLock;
        private bool isRegionCollapsed;
        private bool hasCollapsedPresent;
        private bool? maximizeRequest;

        public PlayerTerminal(int pid, PlayerClient playerClient, Terminal terminal, Action close)
        {
            this.pid = pid;
            this.playerClient = playerClient;
            this.terminal = terminal;
            this.close = close;
            adapter =
                terminal == null ? null : terminal.GetComponentInChildren<TerminalListAdapter>();
            dialog = terminal == null ? null : terminal.GetComponentInParent<uDialog>();
            lines = adapter == null ? null : new TerminalLineTable(adapter);
        }

        public void AddText(string text, bool replace)
        {
            if (adapter == null)
            {
                Print(text, replace);
                return;
            }
            int previous = adapter.Data.Count;
            double position = adapter.GetNormalizedPosition();
            Print(text, replace);
            lines.Add(text, replace, previous);
            RestoreScroll(position);
        }

        public void RemoveLines(int count)
        {
            if (adapter == null)
            {
                return;
            }
            double position = adapter.GetNormalizedPosition();
            lines.Remove(count);
            PlaceCaret();
            RestoreScroll(position);
        }

        public void ReplaceLine(int index, string text)
        {
            if (adapter == null)
            {
                return;
            }
            double position = adapter.GetNormalizedPosition();
            lines.Replace(index, text);
            PlaceCaret();
            RestoreScroll(position);
        }

        public void ClearLines()
        {
            lines?.Clear();
        }

        public void SetScrollLock(bool lockScroll)
        {
            hasScrollLock = lockScroll;
        }

        public void ShowScene(CanvasScene scene, bool isPresent)
        {
            this.scene = scene;
            if (adapter != null && overlay == null && !scene.IsEmpty())
            {
                overlay = CanvasOverlay.Create(adapter.transform.parent, close);
                regionBar = new CanvasRegionBar(
                    adapter.transform.parent,
                    adapter.GetComponentInChildren<TMP_Text>(),
                    ToggleRegion
                );
            }
            if (isPresent && isRegionCollapsed && !scene.IsEmpty())
            {
                hasCollapsedPresent = true;
            }
            if (scene.IsEmpty())
            {
                hasCollapsedPresent = false;
            }
            PlaceRegion();
        }

        public Vector2Int GetSize()
        {
            if (adapter == null)
            {
                return Vector2Int.zero;
            }
            return Vector2Int.RoundToInt(((RectTransform)adapter.transform.parent).rect.size);
        }

        public Vector2Int GetTextSize()
        {
            if (adapter == null)
            {
                return Vector2Int.zero;
            }
            var content = (RectTransform)adapter.transform.parent;
            float height = scene.GetRegionHeight(content.rect.height);
            return Vector2Int.RoundToInt(
                new Vector2(content.rect.width, Math.Max(0f, content.rect.height - height))
            );
        }

        public void Resize(int width, int height)
        {
            if (adapter == null || dialog == null)
            {
                return;
            }
            RectTransform root = dialog.RectTransform;
            Vector2 frame = root.sizeDelta - ((RectTransform)adapter.transform.parent).rect.size;
            Vector2 desktop = GetDesktopSize(root);
            root.sizeDelta = new Vector2(
                Mathf.Clamp(width + frame.x, 1f, desktop.x),
                Mathf.Clamp(height + frame.y, 1f, desktop.y)
            );
            LayoutRebuilder.ForceRebuildLayoutImmediate(root);
            Canvas.ForceUpdateCanvases();
            LayoutRebuilder.ForceRebuildLayoutImmediate(root);
            WindowPlacementManager.OnWindowGeometryChanged(dialog);
            PlaceRegion();
        }

        public void SetMaximization(bool maximize)
        {
            if (dialog == null)
            {
                return;
            }
            bool current =
                RelevantGameMemberTable.DialogMaximizeState != null
                && (bool)RelevantGameMemberTable.DialogMaximizeState.GetValue(dialog);
            if (current != maximize)
            {
                maximizeRequest = maximize;
                dialog.Maximize();
                PlaceRegion();
            }
        }

        public bool IsMaximizationPending()
        {
            if (
                !maximizeRequest.HasValue
                || dialog == null
                || RelevantGameMemberTable.DialogMaximizeState == null
            )
            {
                return false;
            }
            bool current = (bool)RelevantGameMemberTable.DialogMaximizeState.GetValue(dialog);
            if (current != maximizeRequest.Value)
            {
                return true;
            }
            maximizeRequest = null;
            return false;
        }

        public void Move(int x, int y)
        {
            if (dialog == null)
            {
                return;
            }
            RectTransform root = dialog.RectTransform;
            float top = GetDesktopSize(root).y;
            root.localPosition = new Vector3(
                x + root.pivot.x * root.rect.width,
                top - y - (1f - root.pivot.y) * root.rect.height,
                root.localPosition.z
            );
            WindowPlacementManager.OnWindowGeometryChanged(dialog);
        }

        public void SetTitle(string text)
        {
            terminal?.SetWindowTitleText(text);
        }

        public void Release()
        {
            lines?.Clear();
            scene = CanvasScene.Empty;
            PlaceRegion();
            CanvasOverlay removal = overlay;
            overlay = null;
            removal?.Dispose();
            regionBar?.Dispose();
            regionBar = null;
        }

        private void Print(string text, bool replace)
        {
            var message = new MessageClient(
                IdClient.PrintSentClientRpc,
                StringCompressor.Zip(text),
                replace,
                pid
            );
            RelevantGameMemberTable.PlayerClientProcessReceivedData.Invoke(
                playerClient,
                new object[] { message }
            );
        }

        private void PlaceRegion()
        {
            if (adapter == null)
            {
                return;
            }
            var text = (RectTransform)adapter.transform;
            float height = scene.GetRegionHeight(((RectTransform)text.parent).rect.height);
            float inset =
                scene.IsEmpty() ? 0f
                : isRegionCollapsed ? CanvasRegionBar.Height
                : height + CanvasRegionBar.Height;
            Vector2 offsetMin =
                scene.Dock == DockSide.Bottom ? new Vector2(0f, inset) : Vector2.zero;
            Vector2 offsetMax = scene.Dock == DockSide.Top ? new Vector2(0f, -inset) : Vector2.zero;
            overlay?.Show(scene, height);
            if (overlay != null)
            {
                overlay.gameObject.SetActive(!isRegionCollapsed);
            }
            regionBar?.Show(scene, height, isRegionCollapsed, hasCollapsedPresent);
            if (text.offsetMin == offsetMin && text.offsetMax == offsetMax)
            {
                return;
            }
            text.offsetMin = offsetMin;
            text.offsetMax = offsetMax;
            Canvas.ForceUpdateCanvases();
            if (!hasScrollLock && adapter.Data.Count > 0)
            {
                adapter.ScrollTo(adapter.Data.Count - 1, 1f, 1f);
            }
        }

        private void ToggleRegion()
        {
            isRegionCollapsed = !isRegionCollapsed;
            if (!isRegionCollapsed)
            {
                hasCollapsedPresent = false;
            }
            PlaceRegion();
        }

        /// <summary>
        /// The list blinks its caret into the last line at the character a print left it after
        /// (<c>TerminalListAdapter.Update</c>), which is inside another line's text, and its markup, once lines are
        /// edited; the caret goes to the new last line's end, as after a print.
        /// </summary>
        private void PlaceCaret()
        {
            if (adapter.Data.Count > 0)
            {
                adapter.CursorToEnd();
            }
        }

        private void RestoreScroll(double position)
        {
            if (hasScrollLock)
            {
                adapter.SetNormalizedPosition(position);
            }
        }

        private static Vector2 GetDesktopSize(RectTransform root)
        {
            return root.parent is RectTransform desktop
                ? desktop.rect.size
                : new Vector2(Screen.width, Screen.height);
        }
    }
}

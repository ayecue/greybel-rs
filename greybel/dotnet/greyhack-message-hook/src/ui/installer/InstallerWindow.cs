using System;
using GreyHackMessageHook.Deploy;
using TMPro;
using UnityEngine;

namespace GreyHackMessageHook
{
    /// <summary>
    /// A deploy's window: what the deploy script writes, from its progress lines, while the code editor and terminal
    /// that run it stay hidden. Cancel stops the deploy; after its end the window shows the summary or the failure.
    /// </summary>
    public sealed class InstallerWindow
    {
        public const string IdPrefix = "installer:";
        public const string Title = "Greybel installer";
        private const float Width = 420f;

        /// <summary>A deploy that didn't fail closes its window after this time.</summary>
        private const float CloseSeconds = 8f;

        private readonly HookWindow window;
        private readonly InstallerProgress progress = new InstallerProgress();
        private readonly TextMeshProUGUI status;
        private readonly ProgressBar bar;
        private readonly TextMeshProUGUI summary;
        private readonly HookButton button;
        private float closeTime = float.MaxValue;

        public InstallerWindow(string sessionId, string title, Action cancel)
        {
            window = new HookWindow(
                IdPrefix + sessionId,
                string.IsNullOrEmpty(title) ? Title : Title + HookStyle.Separator + title,
                Width,
                false,
                cancel
            );
            RectTransform content = window.GetContent();
            status = HookStyle.CreateLabel(content, "Status");
            status.enableWordWrapping = false;
            status.overflowMode = TextOverflowModes.Ellipsis;
            bar = new ProgressBar(content);
            summary = HookStyle.CreateLabel(content, "Summary");
            button = new HookButton(window.GetButtonRow(), "Cancel", cancel);
            window.SetPosition(new Vector2(0f, 120f));
            window.SetTick(Tick);
            Show();
        }

        public InstallerProgress GetProgress()
        {
            return progress;
        }

        public bool IsOpen()
        {
            return window.IsOpen();
        }

        public void Apply(Progress step)
        {
            progress.Apply(step);
            Show();
        }

        public void End(string errorMessage)
        {
            progress.End(errorMessage);
            if (!window.IsOpen())
            {
                return;
            }
            button.Change("Close", Close);
            window.SetClose(null);
            if (!progress.HasFailure())
            {
                closeTime = Time.unscaledTime + CloseSeconds;
            }
            Show();
        }

        public void Focus()
        {
            window.Focus();
        }

        public void Close()
        {
            window.Close();
        }

        private void Show()
        {
            if (!window.IsOpen())
            {
                return;
            }
            status.text = progress.GetStatusText();
            bar.Show(progress.GetFraction(), progress.GetCountText());
            summary.text = progress.GetSummaryText();
            summary.gameObject.SetActive(summary.text.Length > 0);
        }

        private void Tick()
        {
            if (Time.unscaledTime >= closeTime)
            {
                Close();
            }
        }
    }
}

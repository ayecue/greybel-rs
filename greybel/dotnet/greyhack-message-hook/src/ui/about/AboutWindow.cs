using System.Globalization;
using GreyHackMessageHook.Protocol;
using TMPro;
using UnityEngine;

namespace GreyHackMessageHook
{
    /// <summary>What the hook serves and runs; read-only.</summary>
    public sealed class AboutWindow
    {
        public const string Id = "about";
        private const float Width = 380f;

        private readonly HookWindow window;
        private readonly TextMeshProUGUI text;

        public AboutWindow()
        {
            window = new HookWindow(Id, "About Greybel", Width, false, null);
            text = HookStyle.CreateLabel(window.GetContent(), "Details");
            text.alignment = TextAlignmentOptions.TopLeft;
            text.lineSpacing = 8f;
            new HookButton(window.GetButtonRow(), "Close", () => window.Close());
            window.SetTick(Show);
            Show();
        }

        public bool IsOpen()
        {
            return window.IsOpen();
        }

        public void Focus()
        {
            window.Focus();
        }

        private void Show()
        {
            text.text = string.Join("\n", Describe());
        }

        private static string[] Describe()
        {
            Duplex.VersionNumber version = GreyHack.Definition.Version;
            int deploys = DeployRegistry.GetSessions().Count;
            int runs = ContextRegistry.GetContexts().Count;
            return new[]
            {
                "Greybel message hook " + PluginInfo.PLUGIN_VERSION,
                "Protocol greyhack "
                    + version.Major.ToString(CultureInfo.InvariantCulture)
                    + "."
                    + version.Minor.ToString(CultureInfo.InvariantCulture),
                "Grey Hack " + GameVersion.Current + HookStyle.Separator + DescribeMode(),
                "Listening on " + Proxy.GetEndpoint(),
                "Connections: " + Proxy.GetConnectionCount().ToString(CultureInfo.InvariantCulture),
                "Features: " + DescribeFeatures(),
                "Ongoing: "
                    + Count(deploys, "deploy", "deploys")
                    + HookStyle.Separator
                    + Count(runs, "run", "runs"),
            };
        }

        private static string DescribeMode()
        {
            switch (ServerAccess.ReadMode())
            {
                case GameMode.SinglePlayer:
                    return "single-player";
                case GameMode.Multiplayer:
                    return "multiplayer";
                default:
                    return "no game";
            }
        }

        private static string DescribeFeatures()
        {
            string features = Plugin.Features?.Value ?? FeatureList.TerminalExtension;
            return features.Trim().Length == 0 ? "none" : features;
        }

        private static string Count(int count, string one, string many)
        {
            return count.ToString(CultureInfo.InvariantCulture) + " " + (count == 1 ? one : many);
        }
    }
}

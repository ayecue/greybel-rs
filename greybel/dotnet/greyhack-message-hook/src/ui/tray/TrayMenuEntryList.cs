using System.Collections.Generic;

namespace GreyHackMessageHook
{
    /// <summary>The entries of the tray icon's menu: the About window, then the ongoing runs and deploys.</summary>
    public static class TrayMenuEntryList
    {
        public const string AboutLabel = "About Greybel";
        public const string RunHeading = "Runs";
        public const string DeployHeading = "Deploys";

        public static List<TrayMenuEntry> Create(
            IReadOnlyList<RunSummary> runs,
            IReadOnlyList<DeploySummary> deploys
        )
        {
            var entries = new List<TrayMenuEntry>
            {
                new TrayMenuEntry(TrayMenuEntryKind.About, AboutLabel, ""),
            };
            if (runs.Count > 0)
            {
                entries.Add(new TrayMenuEntry(TrayMenuEntryKind.Heading, RunHeading, ""));
                foreach (RunSummary run in runs)
                {
                    entries.Add(
                        new TrayMenuEntry(
                            TrayMenuEntryKind.Run,
                            run.ProgramName + HookStyle.Separator + run.StateLine,
                            run.ContextId
                        )
                    );
                }
            }
            if (deploys.Count > 0)
            {
                entries.Add(new TrayMenuEntry(TrayMenuEntryKind.Heading, DeployHeading, ""));
                foreach (DeploySummary deploy in deploys)
                {
                    entries.Add(
                        new TrayMenuEntry(
                            TrayMenuEntryKind.Deploy,
                            deploy.Title + HookStyle.Separator + deploy.ProgressText,
                            deploy.SessionId
                        )
                    );
                }
            }
            return entries;
        }
    }
}

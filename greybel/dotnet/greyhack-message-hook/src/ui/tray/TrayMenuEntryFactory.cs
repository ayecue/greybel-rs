using System.Collections.Generic;

namespace GreyHackMessageHook
{
    public static class TrayMenuEntryFactory
    {
        public const string AboutLabel = "About Greybel";
        public const string RunHeader = "Runs";
        public const string DeployHeader = "Deploys";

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
                entries.Add(new TrayMenuEntry(TrayMenuEntryKind.Header, RunHeader, ""));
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
                entries.Add(new TrayMenuEntry(TrayMenuEntryKind.Header, DeployHeader, ""));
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

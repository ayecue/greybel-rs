using System;
using System.Collections.Generic;
using System.Linq;

namespace GreyHackMessageHook
{
    /// <summary>Greybel's tray icon and the windows it opens; on Unity's main thread only.</summary>
    public static class HookDesktop
    {
        private static readonly Dictionary<string, RunMonitor> Monitors =
            new Dictionary<string, RunMonitor>();
        private static TrayIcon tray;
        private static HookMenu menu;
        private static AboutWindow about;

        public static void ShowTray(IconBarChat chat)
        {
            if (tray != null)
            {
                HookStyle.Destroy(tray.gameObject);
            }
            tray = TrayIcon.Create(chat);
        }

        public static TrayIcon GetTray()
        {
            return tray;
        }

        /// <summary>The ongoing runs and deploys, queued deploys included.</summary>
        public static int GetActivityCount()
        {
            return ContextRegistry.GetCount() + DeployRegistry.GetCount();
        }

        public static List<TrayMenuEntry> GetMenuEntries()
        {
            List<RunSummary> runs = ContextRegistry
                .GetContexts()
                .OrderBy(process => process.ContextId, StringComparer.Ordinal)
                .Select(process => new RunSummary(
                    process.ContextId,
                    process.ProgramName,
                    RunStateLine.Create(
                        process.GetPhase(),
                        process.PauseLine,
                        process.GetDuration()
                    )
                ))
                .ToList();
            List<DeploySummary> deploys = DeployRegistry
                .GetSessions()
                .Select(session => new DeploySummary(
                    session.GetId(),
                    session.GetTitle(),
                    session.DescribeProgress()
                ))
                .ToList();
            return TrayMenuEntryList.Create(runs, deploys);
        }

        public static HookMenu GetMenu()
        {
            return menu != null && menu.IsOpen() ? menu : null;
        }

        public static void OpenMenu()
        {
            if (tray == null)
            {
                return;
            }
            menu?.Close();
            var entries = new List<(string Label, Action Press)>();
            foreach (TrayMenuEntry entry in GetMenuEntries())
            {
                entries.Add((entry.Label, CreateAction(entry)));
            }
            menu = new HookMenu(tray.GetRect(), entries);
        }

        public static void OpenAbout()
        {
            if (about == null || !about.IsOpen())
            {
                about = new AboutWindow();
            }
            about.Focus();
        }

        public static void OpenRunMonitor(string contextId)
        {
            if (Monitors.TryGetValue(contextId, out RunMonitor monitor) && monitor.IsOpen())
            {
                monitor.Focus();
                return;
            }
            ContextRegistry.ContextProcess process = ContextRegistry.GetContext(contextId);
            if (process?.Terminal == null)
            {
                return;
            }
            foreach (
                string id in Monitors
                    .Where(item => !item.Value.IsOpen())
                    .Select(item => item.Key)
                    .ToList()
            )
            {
                Monitors.Remove(id);
            }
            Monitors[contextId] = new RunMonitor(process);
        }

        private static Action CreateAction(TrayMenuEntry entry)
        {
            string id = entry.Id;
            switch (entry.Kind)
            {
                case TrayMenuEntryKind.About:
                    return OpenAbout;
                case TrayMenuEntryKind.Run:
                    return () => OpenRunMonitor(id);
                case TrayMenuEntryKind.Deploy:
                    return () => DeployRegistry.Find(id)?.FocusInstaller();
                default:
                    return null;
            }
        }
    }
}

using System;
using System.Collections.Generic;
using System.Text;
using BepInEx.Logging;

namespace GreyHackBrowser.Native
{
    /// <summary>
    /// The Rust bridge to Ultralight: starts it on the first page, and passes its events to the views on the main
    /// thread.
    /// </summary>
    internal static unsafe class BrowserBridge
    {
        private static readonly Dictionary<uint, BrowserView> Views =
            new Dictionary<uint, BrowserView>();
        private static bool unavailable;
        private static int polledFrame = -1;

        public static bool IsActive
        {
            get
            {
                try
                {
                    return !unavailable && NativeMethods.greyhack_browser_is_active();
                }
                catch (Exception)
                {
                    return false;
                }
            }
        }

        /// <summary>Starts the bridge if needed; false if Ultralight can't run, after which the game's renderer stays.</summary>
        public static bool TryStart()
        {
            if (unavailable)
                return false;

            try
            {
                if (NativeMethods.greyhack_browser_is_active())
                    return true;

                byte[] folder = Encoding.UTF8.GetBytes(Plugin.Folder);
                BrowserStartStatus status;

                fixed (byte* folderData = folder)
                    status = NativeMethods.greyhack_browser_start(folderData, (nuint)folder.Length);

                PollEvents();

                if (
                    status != BrowserStartStatus.Success
                    && status != BrowserStartStatus.AlreadyActive
                )
                {
                    Plugin.Log.LogError($"Ultralight did not start: {status}");
                    unavailable = true;
                    return false;
                }

                return true;
            }
            catch (Exception exception)
                when (exception is DllNotFoundException || exception is EntryPointNotFoundException)
            {
                Plugin.Log.LogError($"The browser bridge library is missing: {exception.Message}");
                unavailable = true;
                return false;
            }
        }

        public static void Stop()
        {
            if (!IsActive)
                return;

            foreach (var view in new List<BrowserView>(Views.Values))
                view.Dispose();

            NativeMethods.greyhack_browser_stop();
        }

        public static void Add(BrowserView view) => Views[view.Id] = view;

        public static void Remove(BrowserView view) => Views.Remove(view.Id);

        /// <summary>Passes the bridge's events to their views, once per Unity frame.</summary>
        public static void PollEvents()
        {
            if (polledFrame == UnityEngine.Time.frameCount)
                return;

            polledFrame = UnityEngine.Time.frameCount;

            BrowserEvent browserEvent;

            while (NativeMethods.greyhack_browser_next_event(&browserEvent))
                Dispatch(browserEvent);
        }

        public static string Read(BrowserText text) =>
            text.length == 0 ? string.Empty : Encoding.UTF8.GetString(text.data, (int)text.length);

        private static void Dispatch(BrowserEvent browserEvent)
        {
            if (browserEvent.kind == BrowserEventKind.Log)
            {
                Log((BrowserLogLevel)browserEvent.level, Read(browserEvent.message));
                return;
            }

            if (Views.TryGetValue(browserEvent.view, out var view))
                view.Receive(browserEvent);
        }

        private static void Log(BrowserLogLevel level, string message)
        {
            var bepInExLevel = level switch
            {
                BrowserLogLevel.Fatal => LogLevel.Fatal,
                BrowserLogLevel.Error => LogLevel.Error,
                BrowserLogLevel.Warning => LogLevel.Warning,
                BrowserLogLevel.Information => LogLevel.Info,
                _ => LogLevel.Debug,
            };

            Plugin.Log.Log(bepInExLevel, message);
        }
    }
}

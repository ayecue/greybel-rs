using System;
using System.Collections.Generic;
using HarmonyLib;
using PowerUI;
using UnityEngine;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>Fall back to PowerUI when a view can't be created.</summary>
    [HarmonyPatch(typeof(HtmlBrowser))]
    internal static class HtmlBrowserPatch
    {
        private static readonly Dictionary<int, GameBrowserView> Views =
            new Dictionary<int, GameBrowserView>();

        [HarmonyPrefix]
        [HarmonyPatch("LoadWebpage")]
        static bool LoadWebpagePrefix(
            HtmlBrowser __instance,
            string contenidoWeb,
            bool loadListener
        )
        {
            if (!Plugin.Active.Value)
                return true;

            try
            {
                var view = FindOrCreateView(__instance);

                if (view == null)
                    return true;

                view.LoadHtml(RedactCompanyName(__instance, contenidoWeb), loadListener);
                return false;
            }
            catch (Exception exception)
            {
                Plugin.Log.LogError($"PowerUI handles the page after a browser error: {exception}");
                return true;
            }
        }

        /// <summary>PowerUI's listeners of the page's buttons; the view's bootstrap and <see cref="PageButtons"/> replace them.</summary>
        [HarmonyPrefix]
        [HarmonyPatch("AddListeners")]
        static bool AddListenersPrefix(HtmlBrowser __instance) =>
            !Views.ContainsKey(__instance.GetInstanceID());

        [HarmonyPostfix]
        [HarmonyPatch("Update")]
        static void UpdatePostfix(HtmlBrowser __instance)
        {
            if (!Views.TryGetValue(__instance.GetInstanceID(), out var view))
                return;

            try
            {
                view.Update();
            }
            catch (Exception exception)
            {
                Plugin.Log.LogError($"The browser view failed to update: {exception}");
            }
        }

        [HarmonyFinalizer]
        [HarmonyPatch("CloseTaskBar")]
        static void CloseTaskBarFinalizer(HtmlBrowser __instance)
        {
            int id = __instance.GetInstanceID();

            if (!Views.TryGetValue(id, out var view))
                return;

            view.Dispose();
            Views.Remove(id);

            var input = __instance.GetComponent<GameBrowserInput>();

            if (input != null)
                UnityEngine.Object.Destroy(input);
        }

        /// <summary>The main web panel (0) shows the loading screen until its page arrives.</summary>
        [HarmonyPrefix]
        [HarmonyPatch("ShowPanel")]
        static void ShowPanelPrefix(HtmlBrowser __instance, int panel)
        {
            if (panel == 0 && Views.TryGetValue(__instance.GetInstanceID(), out var view))
                view.ShowProgressScreen();
        }

        private static GameBrowserView FindOrCreateView(HtmlBrowser htmlBrowser)
        {
            int id = htmlBrowser.GetInstanceID();

            if (Views.TryGetValue(id, out var view))
            {
                // The renderer ended and took the view with it; a new one starts with the next page.
                if (!view.IsDisposalComplete)
                    return view;

                Views.Remove(id);
            }

            view = GameBrowserView.Create(htmlBrowser);

            if (view == null)
                return null;

            Views[id] = view;
            HidePowerUI(htmlBrowser);

            var input = htmlBrowser.GetComponent<GameBrowserInput>();

            if (input == null)
                input = htmlBrowser.gameObject.AddComponent<GameBrowserInput>();

            input.Initialize(view);
            return view;
        }

        /// <summary>
        /// Stops PowerUI from drawing over the view's texture, and hides the window's scrollbar: Ultralight scrolls the
        /// page itself.
        /// </summary>
        private static void HidePowerUI(HtmlBrowser htmlBrowser)
        {
            var panel = htmlBrowser.GetComponent<HtmlUIPanelCustom>();
            var htmlUI = panel == null ? null : panel.GetHtmlUI();

            if (htmlUI != null)
                htmlUI.OnUpdate = null;

            if (htmlBrowser.scrollbarMain != null)
                htmlBrowser.scrollbarMain.gameObject.SetActive(false);
        }

        /// <summary>Hides the company's name in streaming mode, as the game does.</summary>
        private static string RedactCompanyName(HtmlBrowser htmlBrowser, string html)
        {
            string companyName = Traverse
                .Create(htmlBrowser)
                .Field("nombreEmpresa")
                .GetValue<string>();

            if (
                Util.OS.IsStreamingMode(Util.OS.StreamingMode.URL)
                && !string.IsNullOrEmpty(companyName)
            )
                return html.Replace(companyName.CapitalizeFirstLetter(), "[REDACTED]");

            return html;
        }
    }
}

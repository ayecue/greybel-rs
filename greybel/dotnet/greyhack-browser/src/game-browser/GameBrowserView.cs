using System;
using GreyHackBrowser.Native;
using HarmonyLib;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>Shows the pages of one of the game's <see cref="HtmlBrowser"/> windows in an Ultralight view.</summary>
    internal sealed class GameBrowserView : IDisposable
    {
        private const float ResizeDelay = 0.15f;
        private const int MinimumSize = 100;

        /// <summary>HTML 4's default style sheet (https://www.w3.org/TR/CSS2/sample.html), which PowerUI applies.</summary>
        private const string BaseCss =
            @"
            html, address, blockquote, body, dd, div, dl, dt, fieldset, form,
            frame, frameset, h1, h2, h3, h4, h5, h6, noframes, ol, p, ul,
            center, dir, hr, menu, pre { display: block; unicode-bidi: embed }
            li { display: list-item }
            head { display: none }
            table { display: table }
            tr { display: table-row }
            thead { display: table-header-group }
            tbody { display: table-row-group }
            tfoot { display: table-footer-group }
            col { display: table-column }
            colgroup { display: table-column-group }
            td, th { display: table-cell }
            caption { display: table-caption }
            th { font-weight: bolder; text-align: center }
            caption { text-align: center }
            body { margin: 8px }
            h1 { font-size: 2em; margin: .67em 0 }
            h2 { font-size: 1.5em; margin: .75em 0 }
            h3 { font-size: 1.17em; margin: .83em 0 }
            h4, p, blockquote, ul, fieldset, form, ol, dl, dir, menu { margin: 1.12em 0 }
            h5 { font-size: .83em; margin: 1.5em 0 }
            h6 { font-size: .75em; margin: 1.67em 0 }
            h1, h2, h3, h4, h5, h6, b, strong { font-weight: bolder }
            blockquote { margin-left: 40px; margin-right: 40px }
            i, cite, em, var, address { font-style: italic }
            pre, tt, code, kbd, samp { font-family: monospace }
            pre { white-space: pre }
            button, textarea, input, select { display: inline-block; border-radius: 0px }
            big { font-size: 1.17em }
            small, sub, sup { font-size: .83em }
            sub { vertical-align: sub }
            sup { vertical-align: super }
            table { border-spacing: 2px }
            thead, tbody, tfoot { vertical-align: middle }
            td, th, tr { vertical-align: inherit }
            s, strike, del { text-decoration: line-through }
            hr { border: 1px inset }
            ol, ul, dir, menu, dd { margin-left: 40px }
            ol { list-style-type: decimal }
            ol ul, ul ol, ul ul, ol ol { margin-top: 0; margin-bottom: 0 }
            u, ins { text-decoration: underline }
            center { text-align: center }
            :link, :visited { text-decoration: underline }
            :focus { outline: thin dotted invert }
        ";

        private const string ProgressHtml =
            @"<html><head><style>
* { margin: 0; padding: 0; box-sizing: border-box; }
html, body { height: 100%; background: #0a0a0f; }
.container { display: flex; flex-direction: column; justify-content: center; align-items: center; height: 100%; font-family: sans-serif; }
.spinner { width: 40px; height: 40px; border: 3px solid #222; border-top-color: #4af; border-radius: 50%; animation: spin 0.8s linear infinite; }
.text { margin-top: 16px; color: #667; font-size: 14px; letter-spacing: 2px; }
@keyframes spin { to { transform: rotate(360deg); } }
</style></head><body><div class=""container""><div class=""spinner""></div><div class=""text"">LOADING</div></div></body></html>";

        /// <summary>Sends clicks on the page's buttons to the game and tracks the selected text.</summary>
        private const string ListenerScript =
            @"(function (token) {
    document.querySelectorAll('.btn.btn-primary').forEach(function (button) {
        button.addEventListener('mousedown', function () { __ulb_nc__(token, 'button', this.id || ''); });
    });
    document.addEventListener('selectionchange', function () {
        var selection = window.getSelection();
        __ulb_nc__(token, 'selection', selection ? selection.toString() : '');
    });
})";

        private readonly HtmlBrowser htmlBrowser;
        private readonly RawImage image;
        private readonly BrowserView view;
        private int width;
        private int height;
        private int targetWidth;
        private int targetHeight;
        private float resizeDelay;
        private string selection = string.Empty;

        public bool IsDisposed => view.IsDisposed;

        private GameBrowserView(
            HtmlBrowser htmlBrowser,
            RawImage image,
            BrowserView view,
            int width,
            int height
        )
        {
            this.htmlBrowser = htmlBrowser;
            this.image = image;
            this.view = view;
            this.width = targetWidth = width;
            this.height = targetHeight = height;

            view.Command += ReceiveCommand;
            view.CursorChange += GameCursor.Show;
            view.LoadProgress += ReceiveLoad;
        }

        /// <summary>Creates the view, or returns null when Ultralight can't run.</summary>
        public static GameBrowserView Create(HtmlBrowser htmlBrowser)
        {
            if (!BrowserBridge.TryStart())
                return null;

            GameImageTable.Register();

            var image = htmlBrowser.GetComponent<RawImage>();
            var (width, height) = MeasureImage(image);
            var view = BrowserView.Create(width, height);

            return view == null
                ? null
                : new GameBrowserView(htmlBrowser, image, view, width, height);
        }

        public void LoadHtml(string html) => view.LoadHtml(ToRenderableHtml(html));

        public void ShowLoadingScreen()
        {
            MouseCursor.Singleton?.SetNormalCursor();
            view.LoadHtml(ProgressHtml);
        }

        public void CopySelection()
        {
            if (!string.IsNullOrEmpty(selection))
                GUIUtility.systemCopyBuffer = selection;
        }

        public void SetFocus(bool focused) => view.SetFocus(focused);

        public void FireMouse(
            Vector2 position,
            BrowserMouseAction action,
            BrowserMouseButton button
        ) => view.FireMouse(action, (int)position.x, (int)position.y, button);

        /// <summary>Scrolls by pixels at the view's center.</summary>
        public void Scroll(int deltaX, int deltaY) =>
            view.FireScroll(BrowserScrollUnit.Pixel, deltaX, deltaY, width / 2, height / 2);

        public void FireKey(Event keyEvent) => KeyCodeTable.Fire(view, keyEvent);

        /// <summary>Follows the window's size and shows the newest frame; called on every frame of the window.</summary>
        public void Update()
        {
            BrowserBridge.PollEvents();

            if (IsDisposed || image == null)
                return;

            var (currentWidth, currentHeight) = MeasureImage(image);

            if (currentWidth != targetWidth || currentHeight != targetHeight)
            {
                targetWidth = currentWidth;
                targetHeight = currentHeight;
                resizeDelay = ResizeDelay;
            }

            // The old frame stays visible until the window stops changing size.
            if (resizeDelay > 0)
            {
                resizeDelay -= Time.deltaTime;

                if (resizeDelay <= 0 && (targetWidth != width || targetHeight != height))
                {
                    width = targetWidth;
                    height = targetHeight;
                    view.Resize(width, height);
                }

                return;
            }

            if (view.UpdateTexture())
                image.texture = view.Texture;
        }

        public void Dispose()
        {
            view.Dispose();

            try
            {
                MouseCursor.Singleton?.SetNormalCursor();
            }
            catch (Exception)
            {
                // The game may have destroyed the cursor already.
            }
        }

        private static string ToRenderableHtml(string html)
        {
            string result = LegacyHtmlConverter.RepairMarkup(html);

            result = HtmlTemplateReplacer.Process(result);
            result = LegacyHtmlConverter.Convert(result);
            result = HtmlStyleInjector.Inject(result, BaseCss, 1.2f);
            return HtmlImagePreprocessor.Process(result);
        }

        private static (int width, int height) MeasureImage(RawImage image)
        {
            var rectangle = image?.rectTransform;

            return rectangle == null
                ? (800, 600)
                : (
                    Mathf.Max(MinimumSize, (int)rectangle.rect.width),
                    Mathf.Max(MinimumSize, (int)rectangle.rect.height)
                );
        }

        private void ReceiveLoad(BrowserLoadStage stage, string url)
        {
            if (stage == BrowserLoadStage.DomReady)
                view.EvaluateScript($"{ListenerScript}('{view.Token}');");
        }

        private void ReceiveCommand(string name, string argument)
        {
            switch (name)
            {
                case "button":
                    PressButton(argument);
                    break;
                case "selection":
                    selection = argument;
                    break;
            }
        }

        private void PressButton(string id)
        {
            try
            {
                if (htmlBrowser.panelWebHelper != null)
                {
                    foreach (var helper in htmlBrowser.panelWebHelper)
                        helper.EnableInputs(true);
                }

                ShowButtonPanel(id);
            }
            catch (Exception exception)
            {
                Plugin.Log.LogError($"Button '{id}' failed: {exception}");
            }
        }

        private void ShowButtonPanel(string id)
        {
            switch (id)
            {
                case "Main":
                    htmlBrowser.EnterWeb();
                    break;
                case "HackShopTools":
                    htmlBrowser.ShowHackShop();
                    break;
                case "HackShopExploits":
                    htmlBrowser.ShowHackShopExploits();
                    break;
                case "InformaticaShop":
                    ShowPanel("Shop");
                    Traverse.Create(htmlBrowser).Method("OnShowListInformaticaShop").GetValue();
                    break;
                case "Jobs":
                    ShowPanel("Jobs");
                    htmlBrowser.OnShowListJobs();
                    break;
                case "CTF":
                    htmlBrowser.ShowCTF();
                    break;
                case "JobsPolice":
                    ShowPanel("PoliceJobs");
                    htmlBrowser.OnShowListJobs();
                    break;
                case "RegisterBank":
                    htmlBrowser.ShowBankRegister();
                    break;
                case "LoginBank":
                    ShowPanel("BankLogin");
                    break;
                case "RegisterMail":
                    ShowPanel("MailRegister");
                    break;
                case "Reports":
                    ShowPanel("PoliceReport");
                    break;
                case "ISPConfig":
                    ShowPanel("ISPConfig");
                    break;
                case "CreateCurrency":
                    ShowPanel("CreateCurrency");
                    break;
                case "FindDeviceManual":
                    ShowPanel("PanelFindDeviceManual");
                    break;
            }
        }

        /// <summary>Shows one of the window's <c>SubPanelWebs</c> panels.</summary>
        private void ShowPanel(string panel)
        {
            var panelType = typeof(HtmlBrowser).GetNestedType(
                "SubPanelWebs",
                System.Reflection.BindingFlags.NonPublic
            );

            if (panelType == null)
                return;

            MouseCursor.Singleton?.SetNormalCursor();
            Traverse
                .Create(htmlBrowser)
                .Method("ShowPanel", Enum.Parse(panelType, panel))
                .GetValue();
        }
    }
}

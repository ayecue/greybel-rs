using System;
using System.Text;
using Unity.Collections.LowLevel.Unsafe;
using UnityEngine;

namespace GreyHackBrowser.Native
{
    /// <summary>An Ultralight view: a page, its input and the texture it renders to.</summary>
    internal sealed unsafe class BrowserView : IDisposable
    {
        public readonly uint Id;

        /// <summary>The secret the view's injected scripts pass to <c>__ulb_nc__(token, name, argument)</c>.</summary>
        public readonly string Token;

        public Texture2D Texture { get; private set; }
        public bool IsDisposed { get; private set; }

        /// <summary>A script called <c>__ulb_nc__</c> with the token: the command's name and argument.</summary>
        public event Action<string, string> Command;

        /// <summary>The page requested another cursor, Ultralight's <c>ULCursor</c>.</summary>
        public event Action<int> CursorChange;

        public event Action<BrowserLoadStage, string> LoadProgress;

        private BrowserView(uint id, string token, int width, int height)
        {
            Id = id;
            Token = token;
            Texture = new Texture2D(width, height, TextureFormat.BGRA32, false);
        }

        /// <summary>Creates a view, or returns null if the bridge isn't active.</summary>
        public static BrowserView Create(int width, int height)
        {
            byte* token = stackalloc byte[32];
            uint id = NativeMethods.greyhack_browser_view_create((uint)width, (uint)height, token);

            if (id == 0)
                return null;

            var view = new BrowserView(id, Encoding.ASCII.GetString(token, 32), width, height);

            BrowserBridge.Add(view);
            return view;
        }

        public void LoadHtml(string html)
        {
            byte[] bytes = Encoding.UTF8.GetBytes(html);

            fixed (byte* data = bytes)
                NativeMethods.greyhack_browser_view_load_html(Id, data, (nuint)bytes.Length);
        }

        /// <summary>Runs the script once the page's DOM is ready.</summary>
        public void EvaluateScript(string script)
        {
            byte[] bytes = Encoding.UTF8.GetBytes(script);

            fixed (byte* data = bytes)
                NativeMethods.greyhack_browser_view_evaluate_script(Id, data, (nuint)bytes.Length);
        }

        public void Resize(int width, int height) =>
            NativeMethods.greyhack_browser_view_resize(Id, (uint)width, (uint)height);

        public void FireMouse(BrowserMouseAction action, int x, int y, BrowserMouseButton button) =>
            NativeMethods.greyhack_browser_view_mouse_event(Id, (uint)action, x, y, (uint)button);

        public void FireScroll(BrowserScrollUnit unit, int deltaX, int deltaY, int x, int y) =>
            NativeMethods.greyhack_browser_view_scroll_event(Id, (uint)unit, deltaX, deltaY, x, y);

        public void FireKey(
            BrowserKeyAction action,
            int virtualKeyCode,
            BrowserKeyModifier modifiers,
            char character
        ) =>
            NativeMethods.greyhack_browser_view_key_event(
                Id,
                (uint)action,
                virtualKeyCode,
                (uint)modifiers,
                character
            );

        public void SetFocus(bool focused) =>
            NativeMethods.greyhack_browser_view_set_focus(Id, focused);

        /// <summary>
        /// Copies the newest frame into <see cref="Texture"/>, replacing it when the frame's size differs; false if
        /// nothing new was rendered.
        /// </summary>
        public bool UpdateTexture()
        {
            BrowserFrame frame;
            var status = CopyFrame(&frame);

            if (status == BrowserFrameStatus.SizeMismatch && frame.width > 0 && frame.height > 0)
            {
                UnityEngine.Object.Destroy(Texture);
                Texture = new Texture2D(
                    (int)frame.width,
                    (int)frame.height,
                    TextureFormat.BGRA32,
                    false
                );
                status = CopyFrame(&frame);
            }

            if (status != BrowserFrameStatus.NewFrame)
                return false;

            Texture.Apply(false);
            return true;
        }

        internal void Receive(BrowserEvent browserEvent)
        {
            switch (browserEvent.kind)
            {
                case BrowserEventKind.Command:
                    Command?.Invoke(
                        BrowserBridge.Read(browserEvent.name),
                        BrowserBridge.Read(browserEvent.argument)
                    );
                    break;
                case BrowserEventKind.Cursor:
                    CursorChange?.Invoke(browserEvent.cursor);
                    break;
                case BrowserEventKind.Load:
                    LoadProgress?.Invoke(browserEvent.stage, BrowserBridge.Read(browserEvent.url));
                    break;
                case BrowserEventKind.Console
                    when (BrowserMessageLevel)browserEvent.level == BrowserMessageLevel.Error:
                    Plugin.Log.LogWarning(
                        $"Page script error: {BrowserBridge.Read(browserEvent.message)} ({BrowserBridge.Read(browserEvent.source)}:{browserEvent.line}:{browserEvent.column})"
                    );
                    break;
            }
        }

        private BrowserFrameStatus CopyFrame(BrowserFrame* frame)
        {
            var pixels = Texture.GetRawTextureData<byte>();

            return NativeMethods.greyhack_browser_view_copy_frame(
                Id,
                (byte*)NativeArrayUnsafeUtility.GetUnsafePtr(pixels),
                (uint)Texture.width,
                (uint)Texture.height,
                frame
            );
        }

        public void Dispose()
        {
            if (IsDisposed)
                return;

            IsDisposed = true;
            BrowserBridge.Remove(this);
            NativeMethods.greyhack_browser_view_destroy(Id);
            UnityEngine.Object.Destroy(Texture);
        }
    }
}

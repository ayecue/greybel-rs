using System;
using TerminalPoolSystem;
using TMPro;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UI;
using Util;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook
{
    public sealed class TerminalMirror : IDisposable
    {
        private readonly GameObject owner;
        private readonly Camera camera;
        private readonly RenderTexture target;
        private readonly Texture2D pixels;
        private readonly TerminalListAdapter adapter;
        private readonly bool defaultTheme;

        public TerminalMirror(int width, int height, bool defaultTheme)
        {
            this.defaultTheme = defaultTheme;
            if (width <= 0 || height <= 0)
            {
                throw new ArgumentException("Terminal image width and height must be positive");
            }
            if (SystemInfo.graphicsDeviceType == GraphicsDeviceType.Null)
            {
                throw new InvalidOperationException(
                    "Grey Hack has no graphics device; terminal images are unavailable"
                );
            }

            owner = new GameObject("TerminalMirror");
            owner.transform.position = new Vector3(100000f, 100000f, 100000f);
            Canvas canvas = CreateCanvas(owner, width, height);
            camera = CreateCamera(owner, width, height, defaultTheme);
            canvas.worldCamera = camera;
            adapter = CreateAdapter(canvas, defaultTheme);
            Canvas.ForceUpdateCanvases();
            ApplyTextColor(adapter, defaultTheme);
            Canvas.ForceUpdateCanvases();

            target = new RenderTexture(width, height, 24, RenderTextureFormat.ARGB32)
            {
                antiAliasing = Math.Max(1, QualitySettings.antiAliasing),
            };
            target.Create();
            camera.targetTexture = target;
            pixels = new Texture2D(width, height, TextureFormat.RGBA32, false);
        }

        public void AddText(string text, bool replace)
        {
            adapter.AddText(text, false, false, false, -1, replace, true);
            UpdateScroll();
        }

        public void ClearScreen()
        {
            adapter.ClearScreen();
            UpdateScroll();
        }

        public byte[] Capture()
        {
            ApplyTextColor(adapter, defaultTheme);
            Canvas.ForceUpdateCanvases();
            camera.Render();
            RenderTexture previous = RenderTexture.active;
            try
            {
                RenderTexture.active = target;
                pixels.ReadPixels(new Rect(0, 0, target.width, target.height), 0, 0);
                pixels.Apply(false, false);
            }
            finally
            {
                RenderTexture.active = previous;
            }

            return pixels.EncodeToPNG();
        }

        public void Dispose()
        {
            if (pixels != null)
            {
                Object.Destroy(pixels);
            }
            if (target != null)
            {
                target.Release();
                Object.Destroy(target);
            }
            if (owner != null)
            {
                Object.Destroy(owner);
            }
        }

        private static Canvas CreateCanvas(GameObject owner, int width, int height)
        {
            GameObject child = new GameObject("Content", typeof(RectTransform), typeof(Canvas));
            child.transform.SetParent(owner.transform, false);
            child.SetActive(false);
            child.layer = LayerMask.NameToLayer("UI");
            RectTransform rect = (RectTransform)child.transform;
            rect.sizeDelta = new Vector2(width, height);
            rect.localScale = Vector3.one;
            Canvas canvas = child.GetComponent<Canvas>();
            canvas.renderMode = RenderMode.WorldSpace;
            return canvas;
        }

        private static Camera CreateCamera(
            GameObject owner,
            int width,
            int height,
            bool defaultTheme
        )
        {
            GameObject child = new GameObject("Camera", typeof(Camera));
            child.transform.SetParent(owner.transform, false);
            child.transform.localPosition = new Vector3(0f, 0f, -100f);
            Camera camera = child.GetComponent<Camera>();
            camera.enabled = false;
            camera.orthographic = true;
            camera.orthographicSize = height / 2f;
            camera.aspect = (float)width / height;
            camera.nearClipPlane = 0.1f;
            camera.farClipPlane = 1000f;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = GetTheme(defaultTheme).terminalBackground;
            camera.cullingMask = 1 << LayerMask.NameToLayer("UI");
            camera.useOcclusionCulling = false;
            camera.allowHDR = false;
            return camera;
        }

        private static TerminalListAdapter CreateAdapter(Canvas canvas, bool defaultTheme)
        {
            GameObject prefab = Object.FindObjectOfType<PoolPrefabs>().GetPrefab("Terminal");
            GameObject instance = Object.Instantiate(prefab, canvas.transform, false);
            instance.SetActive(false);
            TerminalListAdapter adapter = instance.GetComponentInChildren<TerminalListAdapter>(
                true
            );
            if (adapter == null)
            {
                Object.Destroy(instance);
                throw new InvalidOperationException(
                    "The Terminal prefab has no TerminalListAdapter"
                );
            }

            adapter.transform.SetParent(canvas.transform, false);
            Object.Destroy(instance);
            foreach (
                SelectableTerminal selectable in adapter.GetComponentsInChildren<SelectableTerminal>(
                    true
                )
            )
            {
                selectable.enabled = false;
            }
            RectTransform rect = (RectTransform)adapter.transform;
            rect.anchorMin = Vector2.zero;
            rect.anchorMax = Vector2.one;
            rect.offsetMin = Vector2.zero;
            rect.offsetMax = Vector2.zero;
            rect.localScale = Vector3.one;
            canvas.gameObject.SetActive(true);
            Canvas.ForceUpdateCanvases();

            UI_Theme theme = GetTheme(defaultTheme);
            Image background = adapter.GetComponent<Image>();
            if (background != null)
            {
                background.color = theme.terminalBackground;
            }
            adapter.ApplyTheme(theme);
            return adapter;
        }

        private static UI_Theme GetTheme(bool defaultTheme)
        {
            return defaultTheme ? OS.GetDefaultColorTheme() : OS.GetThemeFromFile();
        }

        private static void ApplyTextColor(TerminalListAdapter adapter, bool defaultTheme)
        {
            Color32 color = GetTheme(defaultTheme).terminalText;
            foreach (TMP_Text text in adapter.GetComponentsInChildren<TMP_Text>(true))
            {
                if (!text.overrideColorTags)
                {
                    text.color = color;
                }
            }
        }

        private void UpdateScroll()
        {
            Canvas.ForceUpdateCanvases();
            if (adapter.Data.Count == 0)
            {
                return;
            }

            adapter.ScrollTo(0);
            Canvas.ForceUpdateCanvases();
            adapter.ScrollTo(adapter.Data.Count - 1, 1f, 1f);
            Canvas.ForceUpdateCanvases();
        }
    }
}

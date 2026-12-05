using System;
using TMPro;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>The canvas region of a player's terminal: the scene's render texture at its place and size.</summary>
    public sealed class CanvasOverlay : MonoBehaviour
    {
        private SceneView view;
        private RectTransform sceneRoot;
        private RawImage image;
        private Action close;

        public static CanvasOverlay Create(Transform parent, TMP_FontAsset font, Action close)
        {
            var owner = new GameObject(
                "GreybelCanvasRegion",
                typeof(RectTransform),
                typeof(RectMask2D)
            );
            var root = (RectTransform)owner.transform;
            root.SetParent(parent, false);
            root.localScale = Vector3.one;
            CanvasOverlay overlay = owner.AddComponent<CanvasOverlay>();
            overlay.close = close;
            overlay.view = new SceneView(font);
            var sceneOwner = new GameObject(
                "GreybelScene",
                typeof(RectTransform),
                typeof(RawImage)
            );
            overlay.sceneRoot = (RectTransform)sceneOwner.transform;
            overlay.sceneRoot.SetParent(root, false);
            overlay.sceneRoot.anchorMin = new Vector2(0f, 1f);
            overlay.sceneRoot.anchorMax = new Vector2(0f, 1f);
            overlay.sceneRoot.pivot = new Vector2(0f, 1f);
            overlay.sceneRoot.localScale = Vector3.one;
            overlay.image = sceneOwner.GetComponent<RawImage>();
            overlay.image.raycastTarget = false;
            return overlay;
        }

        /// <summary>Microseconds of the scene's last render, for profiling.</summary>
        public long GetRenderMicroseconds()
        {
            return view?.RenderMicroseconds ?? 0;
        }

        public void Show(RegionFrame frame, float height)
        {
            var root = (RectTransform)transform;
            float edge = frame.Dock == DockSide.Top ? 1f : 0f;
            root.anchorMin = new Vector2(0f, edge);
            root.anchorMax = new Vector2(1f, edge);
            root.pivot = new Vector2(0f, edge);
            root.anchoredPosition = Vector2.zero;
            root.sizeDelta = new Vector2(0f, height);
            SceneFrame scene = frame.Scene;
            image.enabled = scene != null;
            if (scene == null)
            {
                return;
            }
            sceneRoot.anchoredPosition = new Vector2((float)scene.Area.X, (float)-scene.Area.Y);
            sceneRoot.sizeDelta = new Vector2(
                scene.Area.Width * scene.Scale,
                scene.Area.Height * scene.Scale
            );
            view.Show(scene);
            image.texture = view.GetTexture();
        }

        public void Dispose()
        {
            view?.Dispose();
            view = null;
            close = null;
            Object.Destroy(gameObject);
        }

        /// <summary>Draws a frame that arrived after this Unity frame's render.</summary>
        private void LateUpdate()
        {
            view?.RenderPending();
            if (view != null)
            {
                image.texture = view.GetTexture();
            }
        }

        private void OnDestroy()
        {
            view?.Dispose();
            view = null;
            close?.Invoke();
        }
    }
}

using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>One point-filtered image per canvas, in canvas id order.</summary>
    public sealed class CanvasOverlay : MonoBehaviour
    {
        private static readonly Rect RowFlip = new Rect(0f, 1f, 1f, -1f);

        private readonly Dictionary<uint, CanvasImage> images = new Dictionary<uint, CanvasImage>();
        private readonly List<uint> removals = new List<uint>();
        private Action close;

        public static CanvasOverlay Create(Transform parent, Action close)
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
            return overlay;
        }

        public void Show(CanvasScene scene, float height)
        {
            var root = (RectTransform)transform;
            float edge = scene.Dock == DockSide.Top ? 1f : 0f;
            root.anchorMin = new Vector2(0f, edge);
            root.anchorMax = new Vector2(1f, edge);
            root.pivot = new Vector2(0f, edge);
            root.anchoredPosition = Vector2.zero;
            root.sizeDelta = new Vector2(0f, height);

            foreach (CanvasPlacement placement in scene.Placements)
            {
                if (!images.TryGetValue(placement.Id, out CanvasImage image))
                {
                    image = new CanvasImage(transform, placement.Id);
                    images.Add(placement.Id, image);
                }
                image.Show(placement);
            }

            removals.Clear();
            foreach (uint id in images.Keys)
            {
                if (!Contains(scene, id))
                {
                    removals.Add(id);
                }
            }
            foreach (uint id in removals)
            {
                images[id].Dispose();
                images.Remove(id);
            }
        }

        public void Dispose()
        {
            foreach (CanvasImage image in images.Values)
            {
                image.Dispose();
            }
            images.Clear();
            close = null;
            Object.Destroy(gameObject);
        }

        private void OnDestroy()
        {
            foreach (CanvasImage image in images.Values)
            {
                image.Dispose();
            }
            images.Clear();
            close?.Invoke();
        }

        private static bool Contains(CanvasScene scene, uint id)
        {
            foreach (CanvasPlacement placement in scene.Placements)
            {
                if (placement.Id == id)
                {
                    return true;
                }
            }
            return false;
        }

        /// <summary>Canvas rows are top-first and textures bottom-first, so presentation flips the rows.</summary>
        private sealed class CanvasImage
        {
            private readonly GameObject owner;
            private readonly RectTransform root;
            private readonly RawImage image;
            private Texture2D texture;

            /// <summary>The <see cref="CanvasPlacement.Version"/> of the uploaded pixels.</summary>
            private long version = -1;

            public CanvasImage(Transform parent, uint id)
            {
                owner = new GameObject(
                    "GreybelCanvas" + id,
                    typeof(RectTransform),
                    typeof(RawImage)
                );
                root = (RectTransform)owner.transform;
                root.SetParent(parent, false);
                root.anchorMin = new Vector2(0f, 1f);
                root.anchorMax = new Vector2(0f, 1f);
                root.pivot = new Vector2(0f, 1f);
                root.localScale = Vector3.one;
                image = owner.GetComponent<RawImage>();
                image.raycastTarget = false;
                image.uvRect = RowFlip;
            }

            public void Show(CanvasPlacement placement)
            {
                Area area = placement.Area;
                int width = (int)area.Width;
                int height = (int)area.Height;
                root.SetAsLastSibling();
                root.anchoredPosition = new Vector2(area.X, -area.Y);
                root.sizeDelta = new Vector2(
                    area.Width * placement.Scale,
                    area.Height * placement.Scale
                );
                if (version == placement.Version)
                {
                    return;
                }
                version = placement.Version;
                if (texture == null || texture.width != width || texture.height != height)
                {
                    DestroyTexture();
                    texture = new Texture2D(width, height, TextureFormat.RGBA32, false, false)
                    {
                        filterMode = FilterMode.Point,
                        wrapMode = TextureWrapMode.Clamp,
                    };
                    image.texture = texture;
                }
                texture.SetPixelData(placement.Pixels, 0);
                texture.Apply(false, false);
            }

            public void Dispose()
            {
                DestroyTexture();
                if (owner != null)
                {
                    Object.Destroy(owner);
                }
            }

            private void DestroyTexture()
            {
                if (texture != null)
                {
                    Object.Destroy(texture);
                    texture = null;
                }
            }
        }
    }
}

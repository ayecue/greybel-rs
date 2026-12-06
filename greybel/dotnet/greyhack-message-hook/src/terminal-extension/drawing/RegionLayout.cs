using System;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Immutable, so captures can share it.</summary>
    public sealed class RegionLayout
    {
        /// <summary>A printed line (24) and the list's padding below its newest line (10), so that line shows complete.</summary>
        public const float MinTextHeightPixels = 34f;

        /// <summary>The bar that collapses the region, between the region and the text area.</summary>
        public const float BarHeightPixels = 16f;

        public static readonly RegionLayout Empty = new RegionLayout(null, DockSide.Top);

        public readonly SceneFrame Scene;
        public readonly DockSide Dock;

        public RegionLayout(SceneFrame scene, DockSide dock)
        {
            Scene = scene;
            Dock = dock;
        }

        public bool IsEmpty()
        {
            return Scene == null;
        }

        /// <summary>Retains the bar and MinTextHeightPixels, as greybel-terminal-extension's <c>RegionLayout</c>.</summary>
        public float GetRegionHeightPixels(float windowHeightPixels)
        {
            if (Scene == null)
            {
                return 0f;
            }
            float bottom = (float)Scene.Area.Y + Scene.Area.Height * Scene.Scale;
            float limit = windowHeightPixels - MinTextHeightPixels - BarHeightPixels;
            return Math.Max(0f, Math.Min(bottom, limit));
        }

        /// <summary>The region and its bar; the text area is the remainder of the window.</summary>
        public float GetTextInsetPixels(float windowHeightPixels)
        {
            return Scene == null ? 0f : GetRegionHeightPixels(windowHeightPixels) + BarHeightPixels;
        }

        public float GetTextHeightPixels(float windowHeightPixels)
        {
            return Math.Max(0f, windowHeightPixels - GetTextInsetPixels(windowHeightPixels));
        }
    }
}

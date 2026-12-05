using System;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Immutable, so captures can share it.</summary>
    public sealed class RegionFrame
    {
        public const float MinTextHeightPixels = 24f;

        public static readonly RegionFrame Empty = new RegionFrame(null, DockSide.Top);

        public readonly SceneFrame Scene;
        public readonly DockSide Dock;

        public RegionFrame(SceneFrame scene, DockSide dock)
        {
            Scene = scene;
            Dock = dock;
        }

        public bool IsEmpty()
        {
            return Scene == null;
        }

        /// <summary>Retains MinTextHeightPixels for text.</summary>
        public float GetRegionHeightPixels(float windowHeightPixels)
        {
            float bottom =
                Scene == null ? 0f : (float)Scene.Area.Y + Scene.Area.Height * Scene.Scale;
            return Math.Max(0f, Math.Min(bottom, windowHeightPixels - MinTextHeightPixels));
        }
    }
}

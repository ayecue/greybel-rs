using System;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// What the canvas region shows at one moment: the scene's visible frame, if any, and the window edge the region
    /// is docked to; immutable, so captures can share it.
    /// </summary>
    public sealed class RegionFrame
    {
        /// <summary>The text area left beside the region, the height of one printed line.</summary>
        public const float MinTextHeight = 24f;

        public static readonly RegionFrame Empty = new RegionFrame(null, DockSide.Top);

        /// <summary>Null without a shown scene.</summary>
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

        /// <summary>UI pixels; at least <see cref="MinTextHeight"/> remains for text.</summary>
        public float GetRegionHeight(float windowHeight)
        {
            float bottom =
                Scene == null ? 0f : (float)Scene.Area.Y + Scene.Area.Height * Scene.Scale;
            return Math.Max(0f, Math.Min(bottom, windowHeight - MinTextHeight));
        }
    }
}

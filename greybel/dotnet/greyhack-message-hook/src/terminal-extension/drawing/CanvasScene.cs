using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The shown canvas placements at one moment, in id order, and the window edge of their region; immutable, so
    /// captures can share it. Placements are positioned from the region's top left.
    /// </summary>
    public sealed class CanvasScene
    {
        /// <summary>The text area left beside the region, the height of one printed line.</summary>
        public const float MinTextHeight = 24f;

        public static readonly CanvasScene Empty = new CanvasScene(
            new List<CanvasPlacement>(),
            DockSide.Top
        );

        public readonly IReadOnlyList<CanvasPlacement> Placements;
        public readonly DockSide Dock;

        public CanvasScene(IReadOnlyList<CanvasPlacement> placements, DockSide dock)
        {
            Placements = placements;
            Dock = dock;
        }

        public bool IsEmpty()
        {
            return Placements.Count == 0;
        }

        /// <summary>
        /// The height in UI pixels the region takes from a text area of <paramref name="windowHeight"/>: the lowest
        /// placement bottom, with at least <see cref="MinTextHeight"/> retained for text.
        /// </summary>
        public float GetRegionHeight(float windowHeight)
        {
            float bottom = 0f;
            foreach (CanvasPlacement placement in Placements)
            {
                bottom = Math.Max(
                    bottom,
                    placement.Area.Y + placement.Area.Height * placement.Scale
                );
            }
            return Math.Max(0f, Math.Min(bottom, windowHeight - MinTextHeight));
        }

        /// <summary>
        /// Draws the placements over an RGBA image of the window at <paramref name="pixelRatio"/> image pixels per UI
        /// pixel, nearest neighbour, blending pixels that aren't opaque, and clipped to the region. Matches the Rust
        /// crate's composition; <paramref name="isBottomUp"/> takes the image's rows bottom first, as Unity textures
        /// store them.
        /// </summary>
        public void Compose(byte[] rgba, int width, int height, float pixelRatio, bool isBottomUp)
        {
            float regionHeight = GetRegionHeight(height / pixelRatio) * pixelRatio;
            float regionTop = Dock == DockSide.Top ? 0f : height - regionHeight;
            int regionStart = Round(regionTop);
            int regionEnd = Round(regionTop + regionHeight);
            foreach (CanvasPlacement placement in Placements)
            {
                Area area = placement.Area;
                int areaWidth = (int)area.Width;
                int areaHeight = (int)area.Height;
                float pixelSize = placement.Scale * pixelRatio;
                float left = area.X * pixelRatio;
                float top = regionTop + area.Y * pixelRatio;
                float right = Math.Min(left + area.Width * pixelSize, width);
                float bottom = top + area.Height * pixelSize;
                int startX = Round(Math.Max(0f, left));
                int endX = Round(Math.Max(0f, right));
                int startY = Math.Max(regionStart, Round(top));
                int endY = Math.Min(regionEnd, Round(bottom));
                if (startX >= endX || startY >= endY)
                {
                    continue;
                }

                var columns = new int[endX - startX];
                for (int x = startX; x < endX; x++)
                {
                    columns[x - startX] = Math.Min(
                        (int)((x + 0.5f - left) / pixelSize),
                        areaWidth - 1
                    );
                }
                for (int y = startY; y < endY; y++)
                {
                    int row = Math.Min((int)((y + 0.5f - top) / pixelSize), areaHeight - 1);
                    int sourceRow = row * areaWidth;
                    int targetRow = (isBottomUp ? height - 1 - y : y) * width;
                    for (int x = startX; x < endX; x++)
                    {
                        Rgba color = placement.Pixels[sourceRow + columns[x - startX]];
                        if (color.A == 0)
                        {
                            continue;
                        }
                        int offset = (targetRow + x) * 4;
                        if (color.A != byte.MaxValue)
                        {
                            color = color.BlendOver(
                                new Rgba(
                                    rgba[offset],
                                    rgba[offset + 1],
                                    rgba[offset + 2],
                                    rgba[offset + 3]
                                )
                            );
                        }
                        rgba[offset] = color.R;
                        rgba[offset + 1] = color.G;
                        rgba[offset + 2] = color.B;
                        rgba[offset + 3] = color.A;
                    }
                }
            }
        }

        private static int Round(float value)
        {
            return (int)Math.Floor(value + 0.5f);
        }
    }
}

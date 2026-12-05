using System;
using System.Collections.Generic;
using System.Threading;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// An image's pixels as palette indices with a shade each, so a palette change recolors them when they are
    /// resolved. Drawing a translucent color, or a source pixel that has one, stores the blended color by pixel
    /// instead. Mirrors the Rust greybel-terminal-extension <c>SceneImage</c>.
    /// </summary>
    public sealed class SceneImage
    {
        public const ushort NoIndex = ushort.MaxValue;

        /// <summary>Bytes per pixel: its index and shade, and its color in the texture.</summary>
        public const long PixelMemory = 2 + 1 + 4;

        /// <summary>Bytes per blended pixel, a position and a color, as the Rust layer counts them.</summary>
        public const long OverlayMemory = 4 + 4;

        public readonly int Width;
        public readonly int Height;

        /// <summary>A palette index per pixel, <see cref="NoIndex"/> where it is transparent or the overlay has its color.</summary>
        public readonly ushort[] Indices;

        /// <summary>The multiply shade of each pixel's index; 255 for unshaded pixels.</summary>
        public readonly byte[] Shades;

        /// <summary>
        /// By pixel, the color where a translucent color was blended, else alpha 0; such a pixel's index is
        /// <see cref="NoIndex"/>. Null until the first blend.
        /// </summary>
        private Rgba[] overlay;
        private int overlayCount;

        /// <summary>The pixels' colors with the palette of their last resolution, null after a change.</summary>
        private Rgba[] colors;

        /// <summary>
        /// The colors of the resolution before the last. Displays read only the newest frame's colors, so this buffer
        /// is free for the next resolution to write.
        /// </summary>
        private Rgba[] spareColors;
        private Rgba[] lastColors;

        /// <summary>Numbers the resolutions of every image, so a display uploads a texture only when it changed.</summary>
        private static long resolutionCount;

        /// <summary>The number of this image's last resolution after a change.</summary>
        public long Version { get; private set; }

        /// <summary>
        /// The pixel, from its top left, that the sprites and billboards following the image place at their position;
        /// null without one.
        /// </summary>
        public Point Pivot { get; set; }

        public SceneImage(int width, int height, ushort[] indices)
        {
            Width = width;
            Height = height;
            Indices = indices;
            Shades = new byte[indices.Length];
            Array.Fill(Shades, byte.MaxValue);
        }

        public static long GetMemory(long pixelCount)
        {
            return pixelCount * PixelMemory;
        }

        public long GetMemory()
        {
            return GetMemory(Indices.Length) + overlayCount * OverlayMemory;
        }

        public void ClearColors()
        {
            colors = null;
        }

        /// <summary>The pixels' colors, row by row, with <paramref name="palette"/>.</summary>
        public Rgba[] Resolve(ShadedPalette palette)
        {
            if (colors != null)
            {
                return colors;
            }
            Rgba[] result = spareColors ?? new Rgba[Indices.Length];
            int paletteLength = palette.Colors.Length;
            Rgba[][] rows = palette.Rows;
            Rgba[] blends = overlayCount > 0 ? overlay : null;
            for (int pixel = 0; pixel < result.Length; pixel++)
            {
                int index = Indices[pixel];
                if (index >= paletteLength)
                {
                    result[pixel] = blends == null ? default : blends[pixel];
                    continue;
                }
                byte shade = Shades[pixel];
                Rgba[] row = rows[shade] ?? palette.GetRow(shade);
                result[pixel] = row[index];
            }
            spareColors = lastColors;
            lastColors = result;
            colors = result;
            Version = Interlocked.Increment(ref resolutionCount);
            return result;
        }

        public void Replace(ushort[] indices)
        {
            Array.Copy(indices, Indices, Indices.Length);
            Array.Fill(Shades, byte.MaxValue);
            if (overlay != null)
            {
                Array.Clear(overlay, 0, overlay.Length);
            }
            overlayCount = 0;
            Change();
        }

        public void Patch(Area area, ushort[] pixels)
        {
            for (int index = 0; index < pixels.Length; index++)
            {
                Write(
                    SaturatingAdd(area.X, index % (int)area.Width),
                    SaturatingAdd(area.Y, index / (int)area.Width),
                    pixels[index]
                );
            }
            Change();
        }

        public void Fill(Area area, ushort color)
        {
            int left = Math.Max(area.X, 0);
            int top = Math.Max(area.Y, 0);
            int right = (int)Math.Min((long)area.X + area.Width, Width);
            int bottom = (int)Math.Min((long)area.Y + area.Height, Height);
            for (int y = top; y < bottom; y++)
            {
                for (int x = left; x < right; x++)
                {
                    Write(x, y, color);
                }
            }
            Change();
        }

        public void Blit(
            SceneImage source,
            Area area,
            Area sourceArea,
            byte shade,
            ShadedPalette palette
        )
        {
            if (area.Width == 0 || area.Height == 0)
            {
                return;
            }
            long firstColumn = Math.Max(0, -(long)area.X);
            long lastColumn = Math.Min(area.Width, (long)Width - area.X);
            long firstRow = Math.Max(0, -(long)area.Y);
            long lastRow = Math.Min(area.Height, (long)Height - area.Y);
            for (long row = firstRow; row < lastRow; row++)
            {
                int sourceY = SaturatingAdd(
                    sourceArea.Y,
                    ScaleOffset(row, sourceArea.Height, area.Height)
                );
                for (long column = firstColumn; column < lastColumn; column++)
                {
                    int sourceX = SaturatingAdd(
                        sourceArea.X,
                        ScaleOffset(column, sourceArea.Width, area.Width)
                    );
                    if (source.Contains(sourceX, sourceY))
                    {
                        Draw(
                            (int)(area.X + column),
                            (int)(area.Y + row),
                            source,
                            sourceY * source.Width + sourceX,
                            shade,
                            palette
                        );
                    }
                }
            }
            Change();
        }

        public void DrawColumns(
            SceneImage source,
            IReadOnlyList<Column> columns,
            ShadedPalette palette
        )
        {
            ushort[] sourcePixels = source.Indices;
            byte[] sourceShades = source.Shades;
            int sourceWidth = source.Width;
            int sourceHeight = source.Height;
            Rgba[] paletteColors = palette.Colors;
            foreach (Column column in columns)
            {
                if (column.X < 0 || column.X >= Width || column.SourceX >= (uint)sourceWidth)
                {
                    continue;
                }
                bool hasOverlay = overlayCount > 0;
                long bottom = Math.Min((long)column.Top + column.Height, Height);
                int top = Math.Max(0, column.Top);
                long position = column.V + (long)column.Dv * ((long)top - column.Top);
                for (int y = top; y < bottom; y++, position += column.Dv)
                {
                    // Int division where the source row fits an int, as it does unless a step is huge.
                    long shiftedRow = position >> 16;
                    int row =
                        (int)shiftedRow == shiftedRow
                            ? (int)shiftedRow % sourceHeight
                            : (int)(shiftedRow % sourceHeight);
                    if (row < 0)
                    {
                        row += sourceHeight;
                    }
                    int sourcePixel = row * sourceWidth + (int)column.SourceX;
                    ushort index = sourcePixels[sourcePixel];
                    // An opaque unshaded source pixel inline, any other through Draw: a call per pixel is costly in Unity's Mono.
                    if (
                        !hasOverlay
                        && index < paletteColors.Length
                        && paletteColors[index].A == byte.MaxValue
                        && sourceShades[sourcePixel] == byte.MaxValue
                    )
                    {
                        int pixel = y * Width + column.X;
                        Indices[pixel] = index;
                        Shades[pixel] = column.Shade;
                        continue;
                    }
                    Draw(column.X, y, source, sourcePixel, column.Shade, palette);
                    hasOverlay = overlayCount > 0;
                }
            }
            Change();
        }

        public void DrawSpans(SceneImage source, IReadOnlyList<Span> spans, ShadedPalette palette)
        {
            ushort[] sourcePixels = source.Indices;
            byte[] sourceShades = source.Shades;
            int sourceWidth = source.Width;
            int sourceHeight = source.Height;
            Rgba[] paletteColors = palette.Colors;
            foreach (Span span in spans)
            {
                if (span.Y < 0 || span.Y >= Height)
                {
                    continue;
                }
                bool hasOverlay = overlayCount > 0;
                int first = Math.Max(0, span.X1);
                int end = (int)Math.Min(span.X2, (long)Width);
                long u = span.U + (long)span.Du * ((long)first - span.X1);
                long v = span.V + (long)span.Dv * ((long)first - span.X1);
                int rowStart = span.Y * Width;
                for (int x = first; x < end; x++, u += span.Du, v += span.Dv)
                {
                    // Integer 16.16 positions pick the same pixel as flooring the exact position modulo the size.
                    long shiftedX = u >> 16;
                    long shiftedY = v >> 16;
                    int sourceX =
                        (int)shiftedX == shiftedX
                            ? (int)shiftedX % sourceWidth
                            : (int)(shiftedX % sourceWidth);
                    int sourceY =
                        (int)shiftedY == shiftedY
                            ? (int)shiftedY % sourceHeight
                            : (int)(shiftedY % sourceHeight);
                    if (sourceX < 0)
                    {
                        sourceX += sourceWidth;
                    }
                    if (sourceY < 0)
                    {
                        sourceY += sourceHeight;
                    }
                    int sourcePixel = sourceY * sourceWidth + sourceX;
                    ushort index = sourcePixels[sourcePixel];
                    if (
                        !hasOverlay
                        && index < paletteColors.Length
                        && paletteColors[index].A == byte.MaxValue
                        && sourceShades[sourcePixel] == byte.MaxValue
                    )
                    {
                        Indices[rowStart + x] = index;
                        Shades[rowStart + x] = span.Shade;
                        continue;
                    }
                    Draw(x, span.Y, source, sourcePixel, span.Shade, palette);
                    hasOverlay = overlayCount > 0;
                }
            }
            Change();
        }

        public void DrawLines(IReadOnlyList<Line> lines)
        {
            foreach (Line line in lines)
            {
                DrawLine(line);
            }
            Change();
        }

        /// <summary>A copy for drawing an image into itself from its pixels before the drawing.</summary>
        public SceneImage Copy()
        {
            var copy = new SceneImage(Width, Height, (ushort[])Indices.Clone());
            Array.Copy(Shades, copy.Shades, Shades.Length);
            if (overlay != null)
            {
                copy.overlay = (Rgba[])overlay.Clone();
                copy.overlayCount = overlayCount;
            }
            return copy;
        }

        private void Change()
        {
            colors = null;
        }

        private bool Contains(int x, int y)
        {
            return x >= 0 && y >= 0 && x < Width && y < Height;
        }

        private void Write(int x, int y, ushort color)
        {
            if (Contains(x, y))
            {
                Set(y * Width + x, color, byte.MaxValue);
            }
        }

        private void Set(int pixel, ushort color, byte shade)
        {
            Indices[pixel] = color;
            Shades[pixel] = shade;
            if (overlayCount > 0 && overlay[pixel].A != 0)
            {
                overlay[pixel] = default;
                overlayCount--;
            }
        }

        /// <summary>The color pixel <paramref name="pixel"/> shows with <paramref name="palette"/>.</summary>
        private Rgba ResolvePixel(int pixel, ShadedPalette palette)
        {
            if (overlayCount > 0 && overlay[pixel].A != 0)
            {
                return overlay[pixel];
            }
            ushort index = Indices[pixel];
            if (index >= palette.Colors.Length)
            {
                return default;
            }
            return palette.GetRow(Shades[pixel])[index];
        }

        /// <summary>
        /// Draws pixel <paramref name="sourcePixel"/> of <paramref name="source"/> darkened by
        /// <paramref name="shade"/>; a transparent pixel draws nothing and a translucent color blends over the pixel
        /// into the overlay.
        /// </summary>
        private void Draw(
            int x,
            int y,
            SceneImage source,
            int sourcePixel,
            byte shade,
            ShadedPalette palette
        )
        {
            int pixel = y * Width + x;
            ushort index = source.Indices[sourcePixel];
            if (index == NoIndex)
            {
                if (source.overlayCount == 0 || source.overlay[sourcePixel].A == 0)
                {
                    return;
                }
                Rgba blend = source.overlay[sourcePixel].Darken(shade);
                if (blend.A != byte.MaxValue)
                {
                    blend = blend.BlendOver(ResolvePixel(pixel, palette));
                }
                SetOverlay(pixel, blend);
                return;
            }
            if (index >= palette.Colors.Length)
            {
                return;
            }
            Rgba color = palette.Colors[index];
            if (color.A == 0)
            {
                return;
            }
            byte shadeProduct = CombineShades(source.Shades[sourcePixel], shade);
            if (color.A == byte.MaxValue)
            {
                Set(pixel, index, shadeProduct);
                return;
            }
            SetOverlay(
                pixel,
                palette.GetRow(shadeProduct)[index].BlendOver(ResolvePixel(pixel, palette))
            );
        }

        private void SetOverlay(int pixel, Rgba color)
        {
            overlay ??= new Rgba[Indices.Length];
            if (overlay[pixel].A == 0)
            {
                overlayCount++;
            }
            overlay[pixel] = color;
            Indices[pixel] = NoIndex;
        }

        /// <summary>The shade of a source pixel shaded <paramref name="first"/> drawn with shade <paramref name="second"/>.</summary>
        private static byte CombineShades(byte first, byte second)
        {
            if (first == byte.MaxValue)
            {
                return second;
            }
            if (second == byte.MaxValue)
            {
                return first;
            }
            return (byte)((first * second + 127) / 255);
        }

        private void DrawLine(Line line)
        {
            long dx = Math.Abs((long)line.X1 - line.X0);
            long dy = Math.Abs((long)line.Y1 - line.Y0);
            if (dx == 0 && dy == 0)
            {
                Write(line.X0, line.Y0, line.Color);
                return;
            }
            int stepX =
                line.X0 < line.X1 ? 1
                : line.X0 > line.X1 ? -1
                : 0;
            int stepY =
                line.Y0 < line.Y1 ? 1
                : line.Y0 > line.Y1 ? -1
                : 0;
            bool horizontal = dx >= dy;
            int majorStart = horizontal ? line.X0 : line.Y0;
            int minorStart = horizontal ? line.Y0 : line.X0;
            int majorStep = horizontal ? stepX : stepY;
            int minorStep = horizontal ? stepY : stepX;
            long majorDelta = horizontal ? dx : dy;
            long minorDelta = horizontal ? dy : dx;
            long majorLimit = horizontal ? Width : Height;
            long minorLimit = horizontal ? Height : Width;
            if (
                !FindAxisSteps(
                    majorStart,
                    majorStep,
                    majorDelta,
                    majorLimit,
                    out long first,
                    out long last
                )
            )
            {
                return;
            }
            long initialError = majorDelta / 2;
            if (minorStep == 0)
            {
                if (minorStart < 0 || minorStart >= minorLimit)
                {
                    return;
                }
            }
            else
            {
                long GetValueAt(long step)
                {
                    (long count, _) = AdvanceBresenham(step, majorDelta, minorDelta, initialError);
                    long coordinate = minorStart + (long)minorStep * count;
                    return minorStep < 0 ? -coordinate : coordinate;
                }
                long firstTarget = minorStep < 0 ? 1 - minorLimit : 0;
                long endTarget = minorStep < 0 ? 1 : minorLimit;
                first = FindMinorStep(first, last, firstTarget, GetValueAt);
                if (first > last)
                {
                    return;
                }
                last = FindMinorStep(first, last, endTarget, GetValueAt) - 1;
                if (first > last)
                {
                    return;
                }
            }
            (long minorCount, long error) = AdvanceBresenham(
                first,
                majorDelta,
                minorDelta,
                initialError
            );
            int major = (int)(majorStart + (long)majorStep * first);
            int minor = (int)(minorStart + (long)minorStep * minorCount);
            for (long step = first; step <= last; step++)
            {
                if (horizontal)
                {
                    Write(major, minor, line.Color);
                }
                else
                {
                    Write(minor, major, line.Color);
                }
                major += majorStep;
                error -= minorDelta;
                if (error < 0)
                {
                    minor += minorStep;
                    error += majorDelta;
                }
            }
        }

        /// <summary>The inclusive major-axis step range whose coordinates are inside 0..limit.</summary>
        private static bool FindAxisSteps(
            int start,
            int step,
            long delta,
            long limit,
            out long first,
            out long last
        )
        {
            first = 0;
            last = 0;
            if (step > 0)
            {
                first = Math.Max(-(long)start, 0);
                last = Math.Min(limit - 1 - (long)start, delta);
            }
            else if (step < 0)
            {
                first = Math.Max((long)start - limit + 1, 0);
                last = Math.Min(start, delta);
            }
            else if (start < 0 || start >= limit)
            {
                return false;
            }
            return first <= last;
        }

        /// <summary>The first step in the inclusive range whose monotonic value is at least target.</summary>
        private static long FindMinorStep(
            long first,
            long last,
            long target,
            Func<long, long> value
        )
        {
            long end = last + 1;
            while (first < end)
            {
                long middle = first + (end - first) / 2;
                if (value(middle) >= target)
                {
                    end = middle;
                }
                else
                {
                    first = middle + 1;
                }
            }
            return first;
        }

        /// <summary>Minor advances and error at a major step, from ceil((step * minorDelta - error) / majorDelta).</summary>
        private static (long Count, long Error) AdvanceBresenham(
            long step,
            long majorDelta,
            long minorDelta,
            long initialError
        )
        {
            (long quotient, long remainder) = DivideProduct(step, minorDelta, majorDelta);
            long extra = remainder > initialError ? 1 : 0;
            long count = quotient + extra;
            long error = initialError + extra * majorDelta - remainder;
            return (count, error);
        }

        /// <summary>Quotient and remainder of value * factor / divisor without an overflowing product.</summary>
        private static (long Quotient, long Remainder) DivideProduct(
            long value,
            long factor,
            long divisor
        )
        {
            long quotient = 0;
            long addendQuotient = value / divisor;
            long addend = value % divisor;
            long bits = factor;
            long remainder = 0;
            while (bits != 0)
            {
                if ((bits & 1) != 0)
                {
                    quotient += addendQuotient;
                    remainder += addend;
                    if (remainder >= divisor)
                    {
                        remainder -= divisor;
                        quotient++;
                    }
                }
                bits >>= 1;
                if (bits != 0)
                {
                    addendQuotient *= 2;
                    addend *= 2;
                    if (addend >= divisor)
                    {
                        addend -= divisor;
                        addendQuotient++;
                    }
                }
            }
            return (quotient, remainder);
        }

        private static int SaturatingAdd(int value, int offset)
        {
            long sum = (long)value + offset;
            return sum > int.MaxValue ? int.MaxValue
                : sum < int.MinValue ? int.MinValue
                : (int)sum;
        }

        /// <summary>Nearest-neighbour sampling.</summary>
        private static int ScaleOffset(long offset, long source, long target)
        {
            ulong value = (ulong)offset * (ulong)source / (ulong)Math.Max(target, 1);
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }
    }
}

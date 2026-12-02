using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The palette, canvas entries and images of one terminal, changed by the drawing commands in print order.
    /// Drawing goes to each canvas's hidden buffer; <c>present</c> shows it. Mirrors <c>CanvasLayer</c> of the Rust
    /// crate greybel-terminal-extension, tested against its fixtures.
    /// </summary>
    public sealed class CanvasLayer
    {
        public const int MemoryLimit = 16 * 1024 * 1024;
        public const int PaletteLimit = 4096;
        public const int SizeLimit = 4096;

        public const int ScaleLimit = 4096;
        public const int ScaleUnit = 256;

        private readonly SortedDictionary<uint, CanvasEntry> entries =
            new SortedDictionary<uint, CanvasEntry>();
        private readonly SortedDictionary<uint, SourceImage> images =
            new SortedDictionary<uint, SourceImage>();
        private List<Rgba> palette = new List<Rgba>();
        private DockSide dock = DockSide.Top;
        private long memoryUsage;

        /// <summary>Executes a drawing command; true when the shown scene changed.</summary>
        public bool Apply(Command command)
        {
            switch (command)
            {
                case Command.Dock change:
                    bool isMoved = dock != change.Side;
                    dock = change.Side;
                    return isMoved && HasFront();
                case Command.Palette set:
                    SetPalette(set.Colors);
                    return false;
                case Command.Canvas create:
                    return CreateCanvas(create.CanvasField, create.Area, create.Scale);
                case Command.Frame frame:
                    CanvasEntry target = FindEntry(frame.Canvas);
                    target.Buffer = DecodePixels(frame.Pixels, palette, target.Buffer.Length);
                    return false;
                case Command.Patch patch:
                    Patch(patch.Canvas, patch.Area, patch.Pixels);
                    return false;
                case Command.Fill fill:
                    Fill(fill.Canvas, fill.Area, fill.Color);
                    return false;
                case Command.Image image:
                    UploadImage(image.ImageField, image.Width, image.Height, image.Pixels);
                    return false;
                case Command.Blit blit:
                    Blit(blit);
                    return false;
                case Command.ColumnBatch batch:
                    DrawColumns(batch.Canvas, batch.Image, batch.Columns);
                    return false;
                case Command.SpanBatch spans:
                    DrawSpans(spans.Canvas, spans.Image, spans.Spans);
                    return false;
                case Command.LineBatch lines:
                    DrawLines(lines.Canvas, lines.Lines);
                    return false;
                case Command.Present present:
                    CanvasEntry entry = FindEntry(present.Canvas);
                    entry.Front = (Rgba[])entry.Buffer.Clone();
                    return true;
                case Command.Destroy destroy:
                    CanvasEntry removal = FindEntry(destroy.Canvas);
                    entries.Remove(destroy.Canvas);
                    memoryUsage -= removal.GetMemory();
                    return removal.Front != null;
                default:
                    return false;
            }
        }

        public void Clear()
        {
            palette = new List<Rgba>();
            dock = DockSide.Top;
            entries.Clear();
            images.Clear();
            memoryUsage = 0;
        }

        public CanvasScene GetScene()
        {
            var placements = new List<CanvasPlacement>(entries.Count);
            foreach (KeyValuePair<uint, CanvasEntry> pair in entries)
            {
                if (pair.Value.Front != null)
                {
                    placements.Add(
                        new CanvasPlacement(
                            pair.Key,
                            pair.Value.Area,
                            pair.Value.Scale,
                            pair.Value.Front
                        )
                    );
                }
            }
            return new CanvasScene(placements, dock);
        }

        private bool HasFront()
        {
            foreach (CanvasEntry entry in entries.Values)
            {
                if (entry.Front != null)
                {
                    return true;
                }
            }
            return false;
        }

        private void SetPalette(IReadOnlyList<uint> colors)
        {
            if (colors.Count > PaletteLimit)
            {
                throw new TerminalCommandException(
                    $"a palette has at most {PaletteLimit} colors, not {colors.Count}"
                );
            }
            var result = new List<Rgba>(colors.Count);
            foreach (uint color in colors)
            {
                result.Add(Rgba.FromRgba(color));
            }
            palette = result;
        }

        private bool CreateCanvas(uint id, Area area, uint scale)
        {
            CheckSize(area.Width, area.Height);
            if (scale == 0 || scale > ScaleLimit)
            {
                throw new TerminalCommandException(
                    $"scale {scale} is outside 1 to 4096 (1/256 to 16 UI pixels per canvas pixel)"
                );
            }
            int count = (int)(area.Width * area.Height);
            entries.TryGetValue(id, out CanvasEntry previous);
            long previousMemory = previous?.GetMemory() ?? 0;
            CheckMemory(CanvasEntry.GetMemory(count), previousMemory);
            entries[id] = new CanvasEntry(area, scale / (float)ScaleUnit, new Rgba[count]);
            memoryUsage += CanvasEntry.GetMemory(count) - previousMemory;
            return previous?.Front != null;
        }

        private void Patch(uint id, Area area, IReadOnlyList<ushort> pixels)
        {
            Rgba[] colors = DecodePixels(pixels, palette, (long)area.Width * area.Height);
            CanvasEntry entry = FindEntry(id);
            for (int index = 0; index < colors.Length; index++)
            {
                entry.Write(
                    SaturatingAdd(area.X, index % (int)area.Width),
                    SaturatingAdd(area.Y, index / (int)area.Width),
                    colors[index]
                );
            }
        }

        private void Fill(uint id, Area area, ushort colorIndex)
        {
            Rgba color = FindColor(palette, colorIndex);
            CanvasEntry entry = FindEntry(id);
            int left = Math.Max(area.X, 0);
            int top = Math.Max(area.Y, 0);
            int right = (int)Math.Min((long)area.X + area.Width, entry.Area.Width);
            int bottom = (int)Math.Min((long)area.Y + area.Height, entry.Area.Height);
            int width = (int)entry.Area.Width;
            for (int y = top; y < bottom; y++)
            {
                Array.Fill(entry.Buffer, color, y * width + left, Math.Max(0, right - left));
            }
        }

        private void UploadImage(uint id, uint width, uint height, IReadOnlyList<ushort> pixels)
        {
            CheckSize(width, height);
            int count = (int)(width * height);
            images.TryGetValue(id, out SourceImage previous);
            long previousMemory = previous?.GetMemory() ?? 0;
            CheckMemory(SourceImage.GetMemory(count), previousMemory);
            images[id] = new SourceImage(
                (int)width,
                (int)height,
                DecodePixels(pixels, palette, count)
            );
            memoryUsage += SourceImage.GetMemory(count) - previousMemory;
        }

        private void Blit(Command.Blit blit)
        {
            SourceImage image = FindImage(blit.Image);
            CanvasEntry entry = FindEntry(blit.Canvas);
            Area target = blit.Target;
            Area source = blit.Source;
            if (target.Width == 0 || target.Height == 0)
            {
                return;
            }

            long firstColumn = Math.Max(0, -(long)target.X);
            long lastColumn = Math.Min(target.Width, (long)entry.Area.Width - target.X);
            long firstRow = Math.Max(0, -(long)target.Y);
            long lastRow = Math.Min(target.Height, (long)entry.Area.Height - target.Y);
            for (long row = firstRow; row < lastRow; row++)
            {
                int sourceY = SaturatingAdd(
                    source.Y,
                    ScaleOffset(row, source.Height, target.Height)
                );
                for (long column = firstColumn; column < lastColumn; column++)
                {
                    int sourceX = SaturatingAdd(
                        source.X,
                        ScaleOffset(column, source.Width, target.Width)
                    );
                    if (image.Read(sourceX, sourceY, out Rgba color))
                    {
                        entry.Draw(
                            (int)(target.X + column),
                            (int)(target.Y + row),
                            color,
                            blit.Shade
                        );
                    }
                }
            }
        }

        private void DrawColumns(uint canvasId, uint imageId, IReadOnlyList<Column> columns)
        {
            SourceImage image = FindImage(imageId);
            CanvasEntry entry = FindEntry(canvasId);
            foreach (Column column in columns)
            {
                if (
                    column.X < 0
                    || column.X >= (int)entry.Area.Width
                    || column.SourceX >= (uint)image.Width
                )
                {
                    continue;
                }
                long bottom = Math.Min((long)column.Top + column.Height, entry.Area.Height);
                for (int y = Math.Max(0, column.Top); y < bottom; y++)
                {
                    int sourceY = ScaleOffset((long)y - column.Top, image.Height, column.Height);
                    if (image.Read((int)column.SourceX, sourceY, out Rgba color))
                    {
                        entry.Draw(column.X, y, color, column.Shade);
                    }
                }
            }
        }

        private void DrawSpans(uint canvasId, uint imageId, IReadOnlyList<Span> spans)
        {
            SourceImage image = FindImage(imageId);
            CanvasEntry entry = FindEntry(canvasId);
            foreach (Span span in spans)
            {
                if (span.Y < 0 || span.Y >= (int)entry.Area.Height)
                {
                    continue;
                }
                int first = Math.Max(0, span.X1);
                int end = (int)Math.Min(span.X2, (long)entry.Area.Width);
                for (int x = first; x < end; x++)
                {
                    double offset = (double)x - span.X1;
                    if (
                        image.ReadModulo(
                            (span.U + span.Du * offset) / 65536.0,
                            (span.V + span.Dv * offset) / 65536.0,
                            out Rgba color
                        )
                    )
                    {
                        entry.Draw(x, span.Y, color, span.Shade);
                    }
                }
            }
        }

        private void DrawLines(uint canvasId, IReadOnlyList<Line> lines)
        {
            var colors = new List<Rgba>(lines.Count);
            foreach (Line line in lines)
            {
                colors.Add(FindColor(palette, line.Color));
            }
            CanvasEntry entry = FindEntry(canvasId);
            for (int index = 0; index < lines.Count; index++)
            {
                entry.DrawLine(lines[index], colors[index]);
            }
        }

        private CanvasEntry FindEntry(uint id)
        {
            if (!entries.TryGetValue(id, out CanvasEntry entry))
            {
                throw new TerminalCommandException($"there is no canvas {id}");
            }
            return entry;
        }

        private SourceImage FindImage(uint id)
        {
            if (!images.TryGetValue(id, out SourceImage image))
            {
                throw new TerminalCommandException($"there is no image {id}");
            }
            return image;
        }

        private static Rgba[] DecodePixels(
            IReadOnlyList<ushort> pixels,
            List<Rgba> palette,
            long count
        )
        {
            if (pixels.Count != count)
            {
                throw new TerminalCommandException(
                    $"the command has {pixels.Count} pixels; {count} are needed"
                );
            }
            var colors = new Rgba[pixels.Count];
            for (int index = 0; index < pixels.Count; index++)
            {
                colors[index] = FindColor(palette, pixels[index]);
            }
            return colors;
        }

        private static Rgba FindColor(List<Rgba> palette, ushort index)
        {
            if (index >= palette.Count)
            {
                throw new TerminalCommandException(
                    $"color {index} isn't in the palette of {palette.Count} colors"
                );
            }
            return palette[index];
        }

        private static void CheckSize(uint width, uint height)
        {
            if (width == 0 || height == 0 || width > SizeLimit || height > SizeLimit)
            {
                throw new TerminalCommandException(
                    $"{width} × {height} pixels is outside 1 to 4096 per side"
                );
            }
        }

        private void CheckMemory(long addition, long replacement)
        {
            if (memoryUsage - replacement + addition > MemoryLimit)
            {
                throw new TerminalCommandException(
                    $"canvas and image buffers would use more than {MemoryLimit} bytes"
                );
            }
        }

        private static int SaturatingAdd(int value, int offset)
        {
            long sum = (long)value + offset;
            return sum > int.MaxValue ? int.MaxValue
                : sum < int.MinValue ? int.MinValue
                : (int)sum;
        }

        /// <summary>The source offset that destination offset <paramref name="offset"/> of <paramref name="target"/> samples, nearest neighbour.</summary>
        private static int ScaleOffset(long offset, long source, long target)
        {
            ulong value = (ulong)offset * (ulong)source / (ulong)Math.Max(target, 1);
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }

        private sealed class CanvasEntry
        {
            public readonly Area Area;
            public readonly float Scale;
            public Rgba[] Buffer;
            public Rgba[] Front;

            public CanvasEntry(Area area, float scale, Rgba[] buffer)
            {
                Area = area;
                Scale = scale;
                Buffer = buffer;
            }

            /// <summary>The hidden and the shown buffer.</summary>
            public static long GetMemory(int pixelCount)
            {
                return (long)pixelCount * 2 * 4;
            }

            public long GetMemory()
            {
                return GetMemory(Buffer.Length);
            }

            public void Write(int x, int y, Rgba color)
            {
                int width = (int)Area.Width;
                int height = (int)Area.Height;
                if (x >= 0 && y >= 0 && x < width && y < height)
                {
                    Buffer[y * width + x] = color;
                }
            }

            /// <summary>Draws a shaded image pixel; a transparent image pixel skips the canvas pixel.</summary>
            public void Draw(int x, int y, Rgba color, int shade)
            {
                if (color.A == 0)
                {
                    return;
                }
                int index = y * (int)Area.Width + x;
                Rgba result = color.Darken(shade);
                Buffer[index] =
                    result.A == byte.MaxValue ? result : result.BlendOver(Buffer[index]);
            }

            public void DrawLine(Line line, Rgba color)
            {
                long dx = Math.Abs((long)line.X1 - line.X0);
                long dy = Math.Abs((long)line.Y1 - line.Y0);
                if (dx == 0 && dy == 0)
                {
                    Write(line.X0, line.Y0, color);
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
                long majorLimit = horizontal ? Area.Width : Area.Height;
                long minorLimit = horizontal ? Area.Height : Area.Width;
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
                    long ValueAt(long step)
                    {
                        (long count, _) = AdvanceBresenham(
                            step,
                            majorDelta,
                            minorDelta,
                            initialError
                        );
                        long coordinate = minorStart + (long)minorStep * count;
                        return minorStep < 0 ? -coordinate : coordinate;
                    }
                    long firstTarget = minorStep < 0 ? 1 - minorLimit : 0;
                    long endTarget = minorStep < 0 ? 1 : minorLimit;
                    first = FindMinorStep(first, last, firstTarget, ValueAt);
                    if (first > last)
                    {
                        return;
                    }
                    last = FindMinorStep(first, last, endTarget, ValueAt) - 1;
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
                        Write(major, minor, color);
                    }
                    else
                    {
                        Write(minor, major, color);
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
                else
                {
                    if (start < 0 || start >= limit)
                    {
                        return false;
                    }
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

            /// <summary>Quotient and remainder of value * factor / divisor, with 32 fixed iterations and no overflowing product.</summary>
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
        }

        private sealed class SourceImage
        {
            public readonly int Width;
            public readonly int Height;
            private readonly Rgba[] pixels;

            public SourceImage(int width, int height, Rgba[] pixels)
            {
                Width = width;
                Height = height;
                this.pixels = pixels;
            }

            public static long GetMemory(int pixelCount)
            {
                return (long)pixelCount * 4;
            }

            public long GetMemory()
            {
                return GetMemory(pixels.Length);
            }

            public bool Read(int x, int y, out Rgba color)
            {
                if (x < 0 || y < 0 || x >= Width || y >= Height)
                {
                    color = default;
                    return false;
                }
                color = pixels[y * Width + x];
                return true;
            }

            /// <summary>Samples the texel at the floor of each coordinate after wrapping it into the image.</summary>
            public bool ReadModulo(double x, double y, out Rgba color)
            {
                if (
                    double.IsNaN(x)
                    || double.IsNaN(y)
                    || double.IsInfinity(x)
                    || double.IsInfinity(y)
                )
                {
                    color = default;
                    return false;
                }
                x %= Width;
                y %= Height;
                if (x < 0)
                {
                    x += Width;
                }
                if (y < 0)
                {
                    y += Height;
                }
                color = pixels[(int)Math.Floor(y) * Width + (int)Math.Floor(x)];
                return true;
            }
        }
    }
}

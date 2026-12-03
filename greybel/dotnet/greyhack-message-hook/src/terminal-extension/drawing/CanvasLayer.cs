using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Drawing writes palette indices to a hidden buffer; <c>show</c> resolves them through the current palette and
    /// publishes the colors, so a palette change recolors what is drawn at the next <c>show</c>. Mirrors the Rust
    /// greybel-terminal-extension <c>CanvasLayer</c>.
    /// </summary>
    public sealed class CanvasLayer
    {
        public const int MemoryLimit = 16 * 1024 * 1024;
        public const int PaletteLimit = 4096;
        public const int SizeLimit = 4096;

        public const int LevelLimit = 256;
        public const int ScaleLimit = 4096;
        public const int ScaleUnit = 256;

        private readonly SortedDictionary<uint, CanvasEntry> entries =
            new SortedDictionary<uint, CanvasEntry>();
        private readonly SortedDictionary<uint, SourceImage> images =
            new SortedDictionary<uint, SourceImage>();
        private readonly SortedDictionary<uint, LightTable> lightTables =
            new SortedDictionary<uint, LightTable>();
        private Rgba[] palette = Array.Empty<Rgba>();
        private ShadedPalette shadedPalette = new ShadedPalette(Array.Empty<Rgba>());
        private DockSide dock = DockSide.Top;
        private long memoryUsage;

        /// <summary>Numbers every show, so a display uploads a front buffer only when it has a new frame.</summary>
        private long showCount;

        public bool Apply(Command command)
        {
            switch (command)
            {
                case Command.Dock change:
                    bool hasDockChange = dock != change.Side;
                    dock = change.Side;
                    return hasDockChange && HasFront();
                case Command.Palette set:
                    SetPalette(set.Colors);
                    return false;
                case Command.Canvas create:
                    return CreateCanvas(create.CanvasField, create.Area, create.Scale);
                case Command.Frame frame:
                    CanvasEntry target = FindEntry(frame.Canvas);
                    target.Replace(ReadPixels(frame.Pixels, palette, target.Indices.Length));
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
                case Command.LightTable table:
                    UploadLightTable(table.Table, table.Levels, table.Entries);
                    return false;
                case Command.Shading change:
                    FindEntry(change.Canvas).TableId = change.Table;
                    return false;
                case Command.Show show:
                    FindEntry(show.Canvas).Show(shadedPalette, ++showCount);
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
            palette = Array.Empty<Rgba>();
            shadedPalette = new ShadedPalette(palette);
            dock = DockSide.Top;
            entries.Clear();
            images.Clear();
            lightTables.Clear();
            memoryUsage = 0;
        }

        public uint GetMemory()
        {
            long memory = memoryUsage;
            foreach (CanvasEntry entry in entries.Values)
            {
                memory += entry.GetOverlayMemory();
            }
            return memory > uint.MaxValue ? uint.MaxValue : (uint)memory;
        }

        public DockSide GetDock()
        {
            return dock;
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
                            pair.Value.Front,
                            pair.Value.Version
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
            var result = new Rgba[colors.Count];
            for (int index = 0; index < result.Length; index++)
            {
                result[index] = Rgba.FromRgba(colors[index]);
            }
            palette = result;
            shadedPalette = new ShadedPalette(result);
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
            entries[id] = new CanvasEntry(area, scale / (float)ScaleUnit, count);
            memoryUsage += CanvasEntry.GetMemory(count) - previousMemory;
            return previous?.Front != null;
        }

        private void Patch(uint id, Area area, IReadOnlyList<ushort> pixels)
        {
            ushort[] colors = ReadPixels(pixels, palette, (long)area.Width * area.Height);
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
            FindColor(palette, colorIndex);
            CanvasEntry entry = FindEntry(id);
            int left = Math.Max(area.X, 0);
            int top = Math.Max(area.Y, 0);
            int right = (int)Math.Min((long)area.X + area.Width, entry.Area.Width);
            int bottom = (int)Math.Min((long)area.Y + area.Height, entry.Area.Height);
            for (int y = top; y < bottom; y++)
            {
                for (int x = left; x < right; x++)
                {
                    entry.Write(x, y, colorIndex);
                }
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
                ReadPixels(pixels, palette, count)
            );
            memoryUsage += SourceImage.GetMemory(count) - previousMemory;
        }

        private void UploadLightTable(uint id, uint levels, IReadOnlyList<ushort> tableEntries)
        {
            if (levels == 0 || levels > LevelLimit)
            {
                throw new TerminalCommandException(
                    $"a light table has 1 to 256 levels, not {levels}"
                );
            }
            lightTables.TryGetValue(id, out LightTable previous);
            long previousMemory = previous?.GetMemory() ?? 0;
            var values = new ushort[tableEntries.Count];
            for (int index = 0; index < values.Length; index++)
            {
                values[index] = tableEntries[index];
            }
            var table = new LightTable((int)levels, values);
            CheckMemory(table.GetMemory(), previousMemory);
            lightTables[id] = table;
            memoryUsage += table.GetMemory() - previousMemory;
        }

        /// <summary>
        /// The light table of a canvas whose <c>Shading</c> named <paramref name="id"/>, or null for the multiply; a
        /// light table must have a row per level for every palette color.
        /// </summary>
        private LightTable FindShader(uint id)
        {
            if (id == 0)
            {
                return null;
            }
            if (!lightTables.TryGetValue(id, out LightTable table))
            {
                throw new TerminalCommandException($"there is no light table {id}");
            }
            long target = (long)table.Levels * palette.Length;
            if (table.Entries.Length != target)
            {
                throw new TerminalCommandException(
                    $"light table {id} has {table.Entries.Length} entries; {table.Levels} levels of the palette's {palette.Length} colors need {target}"
                );
            }
            return table;
        }

        private void Blit(Command.Blit blit)
        {
            SourceImage image = FindImage(blit.Image);
            CanvasEntry entry = FindEntry(blit.Canvas);
            RowShader shader = new RowShader(FindShader(entry.TableId), blit.Shade, palette.Length);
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
                    if (image.Read(sourceX, sourceY, out ushort color))
                    {
                        entry.Draw(
                            (int)(target.X + column),
                            (int)(target.Y + row),
                            color,
                            shader,
                            shadedPalette
                        );
                    }
                }
            }
        }

        private void DrawColumns(uint canvasId, uint imageId, IReadOnlyList<Column> columns)
        {
            SourceImage image = FindImage(imageId);
            CanvasEntry entry = FindEntry(canvasId);
            LightTable table = FindShader(entry.TableId);
            ushort[] sourcePixels = image.Pixels;
            int imageWidth = image.Width;
            int imageHeight = image.Height;
            Rgba[] colors = palette;
            ushort[] indices = entry.Indices;
            byte[] shades = entry.Shades;
            int canvasWidth = (int)entry.Area.Width;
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
                var shader = new RowShader(table, column.Shade, palette.Length);
                ushort[] entries = shader.Entries;
                byte shade = entries == null ? shader.Shade : byte.MaxValue;
                bool hasOverlay = entry.HasOverlay();
                long bottom = Math.Min((long)column.Top + column.Height, entry.Area.Height);
                int top = Math.Max(0, column.Top);
                long position = column.V + (long)column.Dv * ((long)top - column.Top);
                for (int y = top; y < bottom; y++, position += column.Dv)
                {
                    // Int division where the image row fits an int, as it does unless a step is huge.
                    long shiftedRow = position >> 16;
                    int row =
                        (int)shiftedRow == shiftedRow
                            ? (int)shiftedRow % imageHeight
                            : (int)(shiftedRow % imageHeight);
                    if (row < 0)
                    {
                        row += imageHeight;
                    }
                    ushort source = sourcePixels[row * imageWidth + column.SourceX];
                    // An opaque pixel inline, any other through CanvasEntry.Draw: a call per pixel is costly in Unity's Mono.
                    if (source >= colors.Length || colors[source].A == 0)
                    {
                        continue;
                    }
                    ushort index = entries == null ? source : entries[shader.RowStart + source];
                    if (!hasOverlay && index < colors.Length && colors[index].A == byte.MaxValue)
                    {
                        int pixel = y * canvasWidth + column.X;
                        indices[pixel] = index;
                        shades[pixel] = shade;
                        continue;
                    }
                    entry.Draw(column.X, y, source, shader, shadedPalette);
                }
            }
        }

        private void DrawSpans(uint canvasId, uint imageId, IReadOnlyList<Span> spans)
        {
            SourceImage image = FindImage(imageId);
            CanvasEntry entry = FindEntry(canvasId);
            LightTable table = FindShader(entry.TableId);
            ushort[] sourcePixels = image.Pixels;
            int imageWidth = image.Width;
            int imageHeight = image.Height;
            Rgba[] colors = palette;
            ushort[] indices = entry.Indices;
            byte[] shades = entry.Shades;
            int canvasWidth = (int)entry.Area.Width;
            foreach (Span span in spans)
            {
                if (span.Y < 0 || span.Y >= (int)entry.Area.Height)
                {
                    continue;
                }
                var shader = new RowShader(table, span.Shade, palette.Length);
                ushort[] entries = shader.Entries;
                byte shade = entries == null ? shader.Shade : byte.MaxValue;
                bool hasOverlay = entry.HasOverlay();
                int first = Math.Max(0, span.X1);
                int end = (int)Math.Min(span.X2, (long)entry.Area.Width);
                long u = span.U + (long)span.Du * ((long)first - span.X1);
                long v = span.V + (long)span.Dv * ((long)first - span.X1);
                int rowStart = span.Y * canvasWidth;
                for (int x = first; x < end; x++, u += span.Du, v += span.Dv)
                {
                    // Integer 16.16 positions pick the same pixel as flooring the exact position modulo the size.
                    long shiftedX = u >> 16;
                    long shiftedY = v >> 16;
                    int sourceX =
                        (int)shiftedX == shiftedX
                            ? (int)shiftedX % imageWidth
                            : (int)(shiftedX % imageWidth);
                    int sourceY =
                        (int)shiftedY == shiftedY
                            ? (int)shiftedY % imageHeight
                            : (int)(shiftedY % imageHeight);
                    if (sourceX < 0)
                    {
                        sourceX += imageWidth;
                    }
                    if (sourceY < 0)
                    {
                        sourceY += imageHeight;
                    }
                    ushort source = sourcePixels[sourceY * imageWidth + sourceX];
                    if (source >= colors.Length || colors[source].A == 0)
                    {
                        continue;
                    }
                    ushort index = entries == null ? source : entries[shader.RowStart + source];
                    if (!hasOverlay && index < colors.Length && colors[index].A == byte.MaxValue)
                    {
                        indices[rowStart + x] = index;
                        shades[rowStart + x] = shade;
                        continue;
                    }
                    entry.Draw(x, span.Y, source, shader, shadedPalette);
                }
            }
        }

        private void DrawLines(uint canvasId, IReadOnlyList<Line> lines)
        {
            foreach (Line line in lines)
            {
                FindColor(palette, line.Color);
            }
            CanvasEntry entry = FindEntry(canvasId);
            foreach (Line line in lines)
            {
                entry.DrawLine(line, line.Color);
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

        /// <summary>The palette indices of a command, each checked against the palette.</summary>
        private static ushort[] ReadPixels(IReadOnlyList<ushort> pixels, Rgba[] palette, long count)
        {
            if (pixels.Count != count)
            {
                throw new TerminalCommandException(
                    $"the command has {pixels.Count} pixels; {count} are needed"
                );
            }
            var indices = new ushort[pixels.Count];
            for (int index = 0; index < pixels.Count; index++)
            {
                FindColor(palette, pixels[index]);
                indices[index] = pixels[index];
            }
            return indices;
        }

        private static Rgba FindColor(Rgba[] palette, ushort index)
        {
            if (index >= palette.Length)
            {
                throw new TerminalCommandException(
                    $"color {index} isn't in the palette of {palette.Length} colors"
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

        /// <summary>Nearest-neighbour sampling.</summary>
        private static int ScaleOffset(long offset, long source, long target)
        {
            ulong value = (ulong)offset * (ulong)source / (ulong)Math.Max(target, 1);
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }

        private sealed class CanvasEntry
        {
            public const ushort NoIndex = ushort.MaxValue;

            /// <summary>Bytes per pixel: its index and shade in the hidden buffer and its color in the shown one.</summary>
            private const long PixelMemory = 2 + 1 + 4;

            /// <summary>Bytes counted per blended pixel, a position and a color, as the Rust layer counts them.</summary>
            private const long OverlayMemory = 4 + 4;

            public readonly Area Area;
            public readonly float Scale;

            /// <summary>A palette index per pixel, <see cref="NoIndex"/> where it is transparent or the overlay has its color.</summary>
            public readonly ushort[] Indices;

            /// <summary>The multiply shade of each pixel's index; 255 for unshaded pixels and those a light table shaded.</summary>
            public readonly byte[] Shades;

            /// <summary>
            /// By pixel, the color where a translucent color was blended over the hidden buffer, else alpha 0; such a
            /// pixel's index is <see cref="NoIndex"/>. Null until the first blend.
            /// </summary>
            private Rgba[] overlay;
            private int overlayCount;

            /// <summary>
            /// The shown colors. Displays read only the newest scene's front buffers, so the previous one is free for
            /// the next show to write.
            /// </summary>
            public Rgba[] Front;
            public long Version;
            private Rgba[] previousFront;

            /// <summary>The light table id of <c>Shading</c>, 0 for the multiply.</summary>
            public uint TableId;

            public CanvasEntry(Area area, float scale, int count)
            {
                Area = area;
                Scale = scale;
                Indices = new ushort[count];
                Array.Fill(Indices, NoIndex);
                Shades = new byte[count];
                Array.Fill(Shades, byte.MaxValue);
            }

            public static long GetMemory(int pixelCount)
            {
                return pixelCount * PixelMemory;
            }

            public long GetMemory()
            {
                return GetMemory(Indices.Length);
            }

            /// <summary>
            /// Whether a translucent color was drawn. A column or span checks it once, as it never draws a pixel
            /// twice.
            /// </summary>
            public bool HasOverlay()
            {
                return overlayCount > 0;
            }

            public long GetOverlayMemory()
            {
                return overlayCount * OverlayMemory;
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
            }

            public void Show(ShadedPalette palette, long version)
            {
                Rgba[] front = previousFront ?? new Rgba[Indices.Length];
                ushort[] indices = Indices;
                byte[] shades = Shades;
                int paletteLength = palette.Colors.Length;
                Rgba[][] rows = palette.Rows;
                Rgba[] blends = overlayCount > 0 ? overlay : null;
                for (int pixel = 0; pixel < front.Length; pixel++)
                {
                    int index = indices[pixel];
                    if (index >= paletteLength)
                    {
                        front[pixel] = blends == null ? default : blends[pixel];
                        continue;
                    }
                    Rgba[] row = rows[shades[pixel]] ?? palette.GetRow(shades[pixel]);
                    front[pixel] = row[index];
                }
                previousFront = Front;
                Front = front;
                Version = version;
            }

            public void Write(int x, int y, ushort color)
            {
                int width = (int)Area.Width;
                int height = (int)Area.Height;
                if (x >= 0 && y >= 0 && x < width && y < height)
                {
                    Set(y * width + x, color, byte.MaxValue);
                }
            }

            /// <summary>
            /// Draws image palette index <paramref name="source"/> shaded by <paramref name="shader"/>; a transparent
            /// source pixel draws nothing and a translucent color blends over the pixel into the overlay.
            /// </summary>
            public void Draw(
                int x,
                int y,
                ushort source,
                in RowShader shader,
                ShadedPalette shadedPalette
            )
            {
                Rgba[] palette = shadedPalette.Colors;
                if (source >= palette.Length)
                {
                    return;
                }
                Rgba color = palette[source];
                if (color.A == 0)
                {
                    return;
                }
                int pixel = y * (int)Area.Width + x;
                ushort index = source;
                byte shade = shader.Shade;
                if (shader.Entries != null)
                {
                    index = shader.Entries[shader.RowStart + source];
                    shade = byte.MaxValue;
                    if (index >= palette.Length)
                    {
                        return;
                    }
                    color = palette[index];
                }
                if (color.A == byte.MaxValue)
                {
                    Set(pixel, index, shade);
                    return;
                }
                Rgba below = Resolve(pixel, shadedPalette);
                overlay ??= new Rgba[Indices.Length];
                if (overlay[pixel].A == 0)
                {
                    overlayCount++;
                }
                overlay[pixel] = shadedPalette.GetRow(shade)[index].BlendOver(below);
                Indices[pixel] = NoIndex;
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
            private Rgba Resolve(int pixel, ShadedPalette palette)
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

            public void DrawLine(Line line, ushort color)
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
                    long GetValueAt(long step)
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

            /// <summary>Palette indices, row by row.</summary>
            public readonly ushort[] Pixels;

            public SourceImage(int width, int height, ushort[] pixels)
            {
                Width = width;
                Height = height;
                Pixels = pixels;
            }

            public static long GetMemory(int pixelCount)
            {
                return (long)pixelCount * 2;
            }

            public long GetMemory()
            {
                return GetMemory(Pixels.Length);
            }

            public bool Read(int x, int y, out ushort color)
            {
                if (x < 0 || y < 0 || x >= Width || y >= Height)
                {
                    color = default;
                    return false;
                }
                color = Pixels[y * Width + x];
                return true;
            }
        }

        private sealed class LightTable
        {
            public readonly int Levels;

            /// <summary><see cref="Levels"/> rows of palette indices, each as long as the palette.</summary>
            public readonly ushort[] Entries;

            public LightTable(int levels, ushort[] entries)
            {
                Levels = levels;
                Entries = entries;
            }

            public long GetMemory()
            {
                return Entries.Length * 2L;
            }
        }

        /// <summary>
        /// The palette's colors multiplied by each shade, <c>(channel * shade + 127) / 255</c>, built per shade on its
        /// first use, so showing a pixel is a table read. At most 255 × 4096 colors.
        /// </summary>
        private sealed class ShadedPalette
        {
            public readonly Rgba[] Colors;

            /// <summary>By shade, null until <see cref="GetRow"/> builds it; shade 255 is <see cref="Colors"/>.</summary>
            public readonly Rgba[][] Rows = new Rgba[byte.MaxValue + 1][];

            public ShadedPalette(Rgba[] colors)
            {
                Colors = colors;
                Rows[byte.MaxValue] = colors;
            }

            public Rgba[] GetRow(byte shade)
            {
                Rgba[] row = Rows[shade];
                if (row != null)
                {
                    return row;
                }
                row = new Rgba[Colors.Length];
                for (int index = 0; index < row.Length; index++)
                {
                    row[index] = Colors[index].Darken(shade);
                }
                Rows[shade] = row;
                return row;
            }
        }

        /// <summary>The shading of one drawn entry, whose shade is fixed: a multiply or one light table row.</summary>
        private readonly struct RowShader
        {
            /// <summary>The light table's entries, or null for the multiply.</summary>
            public readonly ushort[] Entries;

            /// <summary>The first entry of row <c>shade * levels / 256</c>, which is as long as the palette.</summary>
            public readonly int RowStart;
            public readonly byte Shade;

            public RowShader(LightTable table, byte shade, int paletteLength)
            {
                Shade = shade;
                Entries = table?.Entries;
                RowStart = table == null ? 0 : shade * table.Levels / 256 * paletteLength;
            }
        }
    }
}

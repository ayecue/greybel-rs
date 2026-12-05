using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The palette's colors multiplied by each shade, <c>(channel * shade + 127) / 255</c>, built per shade on its
    /// first use, so resolving a pixel is a table read. At most 255 × 4096 colors.
    /// </summary>
    public sealed class ShadedPalette
    {
        public static readonly ShadedPalette Empty = new ShadedPalette(Array.Empty<Rgba>());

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

        public Rgba FindColor(ushort index)
        {
            if (index >= Colors.Length)
            {
                throw new TerminalCommandException(
                    $"color {index} isn't in the palette of {Colors.Length} colors"
                );
            }
            return Colors[index];
        }

        /// <summary>The palette indices of a command, each checked against the palette.</summary>
        public ushort[] ReadPixels(IReadOnlyList<ushort> pixels, long count)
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
                FindColor(pixels[index]);
                indices[index] = pixels[index];
            }
            return indices;
        }
    }
}

using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The model count of each printed line of a terminal: Grey Hack splits a printed line over 256 visible or 2,048
    /// tag characters into several line models, while <c>remove_lines</c> and <c>replace_line</c> count printed
    /// lines.
    /// </summary>
    public sealed class PrintedLineTable
    {
        private const int VisibleLimit = 256;
        private const int TagLimit = 2048;
        private const int ChunkLength = 180;

        private static readonly Regex Tags = new Regex("<.*?>", RegexOptions.Compiled);
        private readonly List<int> modelCounts = new List<int>();

        public int GetCount()
        {
            return modelCounts.Count;
        }

        /// <summary>
        /// Records a print that changed the adapter from <paramref name="previousModelCount"/> to
        /// <paramref name="modelCount"/> models; a print that continues the open line merges with it.
        /// </summary>
        public void Add(string text, bool replace, int previousModelCount, int modelCount)
        {
            var counts = new List<int>();
            int total = 0;
            foreach (string line in SplitLines(text))
            {
                int count = CountModels(line);
                counts.Add(count);
                total += count;
            }
            if (replace)
            {
                modelCounts.Clear();
            }
            else
            {
                RemoveModels(previousModelCount - (modelCount - total));
            }
            modelCounts.AddRange(counts);
        }

        public ModelRange Remove(int count, int modelCount)
        {
            int lineCount = Math.Min(count, modelCounts.Count);
            if (lineCount <= 0)
            {
                return default;
            }
            int models = 0;
            for (int index = modelCounts.Count - lineCount; index < modelCounts.Count; index++)
            {
                models += modelCounts[index];
            }
            modelCounts.RemoveRange(modelCounts.Count - lineCount, lineCount);
            return new ModelRange(modelCount - models, models);
        }

        /// <summary>
        /// Replaces the printed line <paramref name="index"/> from the end with one of
        /// <paramref name="replacementCount"/> models and returns its previous models; empty when out of range.
        /// </summary>
        public ModelRange Replace(int index, int replacementCount, int modelCount)
        {
            if (index < 0 || index >= modelCounts.Count)
            {
                return default;
            }
            int target = modelCounts.Count - 1 - index;
            int start = modelCount;
            for (int line = modelCounts.Count - 1; line >= target; line--)
            {
                start -= modelCounts[line];
            }
            int previous = modelCounts[target];
            modelCounts[target] = replacementCount;
            return new ModelRange(start, previous);
        }

        public void Clear()
        {
            modelCounts.Clear();
        }

        /// <summary>The line models Grey Hack creates for a print; mirrors Assembly-CSharp/TerminalPoolSystem/TerminalListAdapter.cs:212-255.</summary>
        public static List<string> SplitModels(string text)
        {
            var models = new List<string>();
            foreach (string line in SplitLines(text))
            {
                int chunk = GetChunkLength(line);
                if (chunk == 0)
                {
                    models.Add(line);
                    continue;
                }
                for (int start = 0; start < line.Length; start += chunk)
                {
                    models.Add(line.Substring(start, Math.Min(chunk, line.Length - start)));
                }
            }
            return models;
        }

        private static string[] SplitLines(string text)
        {
            if (text.IndexOf('\r') >= 0)
            {
                text = text.Replace("\r\n", "\n").Replace("\r", "\n");
            }
            return text.Split('\n');
        }

        private static int CountModels(string line)
        {
            int chunk = GetChunkLength(line);
            return chunk == 0 ? 1 : (line.Length + chunk - 1) / chunk;
        }

        /// <summary>The chunk length Grey Hack cuts the line into, or 0 when the line stays one model.</summary>
        private static int GetChunkLength(string line)
        {
            if (line.Length <= VisibleLimit)
            {
                return 0;
            }
            int visibleLength = Tags.Replace(line, string.Empty).Length;
            bool isTagOverflow = line.Length - visibleLength > TagLimit;
            if (visibleLength <= VisibleLimit && !isTagOverflow)
            {
                return 0;
            }
            return !isTagOverflow && visibleLength < line.Length / 2
                ? ChunkLength * 5
                : ChunkLength;
        }

        private void RemoveModels(int count)
        {
            while (count > 0 && modelCounts.Count > 0)
            {
                int last = modelCounts[modelCounts.Count - 1];
                if (last > count)
                {
                    modelCounts[modelCounts.Count - 1] = last - count;
                    return;
                }
                count -= last;
                modelCounts.RemoveAt(modelCounts.Count - 1);
            }
        }
    }
}

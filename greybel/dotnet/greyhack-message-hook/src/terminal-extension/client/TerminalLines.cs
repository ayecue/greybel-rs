using System.Collections.Generic;
using TerminalPoolSystem;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>The line models of a terminal list grouped into printed lines, so line commands edit whole printed lines.</summary>
    public sealed class TerminalLines
    {
        private readonly TerminalListAdapter adapter;
        private readonly PrintedLineTable table = new PrintedLineTable();

        public TerminalLines(TerminalListAdapter adapter)
        {
            this.adapter = adapter;
        }

        /// <summary>Records a print after <paramref name="previousModelCount"/> models; the adapter already shows it.</summary>
        public void Add(string text, bool replace, int previousModelCount)
        {
            table.Add(text, replace, previousModelCount, adapter.Data.Count);
        }

        public void Remove(int count)
        {
            ModelRange range = table.Remove(count, adapter.Data.Count);
            if (range.Count > 0)
            {
                adapter.Data.RemoveItems(range.Start, range.Count, freezeEndEdge: true);
            }
        }

        public void Replace(int index, string text)
        {
            List<string> lines = PrintedLineTable.SplitModels(text);
            ModelRange range = table.Replace(index, lines.Count, adapter.Data.Count);
            if (range.Count == 0)
            {
                return;
            }
            adapter.Data.RemoveItems(range.Start, range.Count, freezeEndEdge: true);
            var models = new List<TerminalListItemModel>(lines.Count);
            foreach (string line in lines)
            {
                models.Add(new TerminalListItemModel { line = line });
            }
            adapter.Data.InsertItems(range.Start, models, freezeEndEdge: true);
        }

        public void Clear()
        {
            table.Clear();
        }
    }
}

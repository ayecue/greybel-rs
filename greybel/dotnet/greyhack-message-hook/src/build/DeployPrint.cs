using System.Collections.Generic;
using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook
{
    public static class DeployPrint
    {
        /// <summary>
        /// Adds the progress lines of <paramref name="text"/>, those that start with a line prefix, to
        /// <paramref name="progressLines"/>; the other lines, or null when there are none.
        /// </summary>
        public static string Split(string text, List<string> progressLines)
        {
            var visibleLines = new List<string>();
            foreach (string line in text.Split('\n'))
            {
                if (line.StartsWith(CommandLine.Prefix, System.StringComparison.Ordinal))
                {
                    progressLines.Add(line);
                }
                else
                {
                    visibleLines.Add(line);
                }
            }
            return visibleLines.Count == 0 ? null : string.Join("\n", visibleLines);
        }
    }
}

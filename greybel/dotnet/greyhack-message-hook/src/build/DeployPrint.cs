using System.Collections.Generic;
using System.Globalization;
using GreyHackMessageHook.Deploy;
using GreyHackMessageHook.TerminalExtension;
using Typecast.Binary.Errors;
using Typecast.Termbase;
using Typecast.Termbase.Read;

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

        /// <summary>
        /// The <c>Progress</c> values of a progress line, framed as schemas/deploy describes; empty for a line that
        /// doesn't decode.
        /// </summary>
        public static List<Progress> ReadProgress(string line)
        {
            var steps = new List<Progress>();
            if (
                !line.StartsWith(CommandLine.Prefix, System.StringComparison.Ordinal)
                || line.Length <= CommandLine.Prefix.Length
                || line[line.Length - 1] != CommandLine.Suffix
            )
            {
                return steps;
            }
            string body = line.Substring(
                CommandLine.Prefix.Length,
                line.Length - CommandLine.Prefix.Length - 1
            );
            string[] parts = body.Split(new[] { '|' }, 3);
            if (parts.Length != 3)
            {
                return steps;
            }
            string[] header = parts[0].Split(',');
            if (
                header.Length != 3
                || !ushort.TryParse(
                    header[0],
                    NumberStyles.None,
                    CultureInfo.InvariantCulture,
                    out ushort minor
                )
                || header[1] != "0"
                || !int.TryParse(
                    header[2],
                    NumberStyles.None,
                    CultureInfo.InvariantCulture,
                    out int count
                )
            )
            {
                return steps;
            }
            var reader = new TermbaseReader(parts[1], parts[2]) { Minor = minor };
            try
            {
                for (int index = 0; index < count; index++)
                {
                    steps.Add(Progress.Read(reader));
                }
            }
            catch (DecodeException)
            {
                steps.Clear();
            }
            catch (FieldException)
            {
                steps.Clear();
            }
            return steps;
        }
    }
}

using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Removes the lines in which bash rejected a response line as a command: a snapshot or a request's response that
    /// reached the server after the program ended became bash's input, which prints it followed by
    /// <c>: command not found</c>.
    /// </summary>
    public static class RejectedResponseFilter
    {
        /// <summary>The text without its rejected response lines; null when it has none.</summary>
        public static string Remove(string text)
        {
            if (text.IndexOf(CommandLine.Prefix, StringComparison.Ordinal) < 0)
            {
                return null;
            }
            string[] lines = text.Split('\n');
            var shownLines = new List<string>(lines.Length);
            foreach (string line in lines)
            {
                if (!IsRejection(line))
                {
                    shownLines.Add(line);
                }
            }
            return shownLines.Count == lines.Length ? null : string.Join("\n", shownLines);
        }

        /// <summary>A line with text around a response line, such as bash's rejection of it.</summary>
        private static bool IsRejection(string line)
        {
            string responseLine = CommandLine.FindPromptLine(line);
            if (responseLine == null || responseLine.Length == line.Length)
            {
                return false;
            }
            try
            {
                return CommandLine.ReadResponse(responseLine) != null;
            }
            catch (TerminalCommandException)
            {
                return false;
            }
        }
    }
}

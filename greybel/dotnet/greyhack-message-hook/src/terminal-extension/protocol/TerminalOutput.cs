using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    public readonly struct TerminalSegment
    {
        public readonly string Text;
        public readonly Command Command;
        public readonly int Index;

        public TerminalSegment(string text, Command command, int index = 0)
        {
            Text = text;
            Command = command;
            Index = index;
        }
    }

    public sealed class TerminalOutput
    {
        public readonly List<TerminalSegment> Segments = new List<TerminalSegment>();

        public bool HasCommandLines { get; private set; }

        public int CommandCharacterCount { get; private set; }

        public int PresentCount { get; private set; }

        public static bool HasCommandLine(string text)
        {
            return text.IndexOf(CommandLine.Prefix, StringComparison.Ordinal) >= 0;
        }

        public static TerminalOutput Split(string text, bool measure)
        {
            var output = new TerminalOutput();
            if (!HasCommandLine(text))
            {
                output.Segments.Add(new TerminalSegment(text, null));
                return output;
            }

            int textStart = -1;
            int textEnd = 0;
            int lineStart = 0;
            while (lineStart <= text.Length)
            {
                int separator = text.IndexOf('\n', lineStart);
                int lineEnd = separator < 0 ? text.Length : separator;
                List<CommandLine.Result> results = CommandLine.ReadCommands(
                    text,
                    lineStart,
                    lineEnd
                );
                if (results == null)
                {
                    if (textStart < 0)
                    {
                        textStart = lineStart;
                    }
                    textEnd = lineEnd;
                }
                else
                {
                    output.AddText(text, ref textStart, textEnd);
                    output.HasCommandLines = true;
                    if (measure)
                    {
                        output.CommandCharacterCount += lineEnd - lineStart;
                    }
                    for (int index = 0; index < results.Count; index++)
                    {
                        CommandLine.Result result = results[index];
                        if (measure && result.Command is Command.Present)
                        {
                            output.PresentCount++;
                        }
                        output.Segments.Add(
                            result.Command == null
                                ? new TerminalSegment(
                                    CommandLine.DescribeFailure(index, null, result.Error),
                                    null
                                )
                                : new TerminalSegment(null, result.Command, index)
                        );
                    }
                }
                if (separator < 0)
                {
                    break;
                }
                lineStart = separator + 1;
            }
            output.AddText(text, ref textStart, textEnd);
            return output;
        }

        private void AddText(string text, ref int start, int end)
        {
            if (start < 0)
            {
                return;
            }
            Segments.Add(new TerminalSegment(text.Substring(start, end - start), null));
            start = -1;
        }
    }
}

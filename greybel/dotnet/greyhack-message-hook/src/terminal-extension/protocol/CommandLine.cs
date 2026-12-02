#nullable enable
using System;
using System.Collections.Generic;
using Typecast.Binary.Errors;
using Typecast.Termbase.Read;
using Typecast.Termbase.Write;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// One printed terminal extension line: <c>ESC ] gb ;</c>, a schema minor, termbase values, then BEL. Commands
    /// form a batch; a response contains one value.
    /// </summary>
    public static class CommandLine
    {
        public const ushort Minor = 0;
        public const string Prefix = "\u001b]gb;";
        public const string Probe = "<alpha=#00>";
        public const char Suffix = '\u0007';
        public const uint Version = 1;

        public readonly struct Result
        {
            public readonly Command? Command;
            public readonly TerminalCommandException? Error;

            public Result(Command command)
            {
                Command = command;
                Error = null;
            }

            public Result(TerminalCommandException error)
            {
                Command = null;
                Error = error;
            }
        }

        public static bool IsLine(string line)
        {
            return FindBody(line, 0, line.Length, out _, out _);
        }

        public static string WriteCommands(IReadOnlyList<Command> commands)
        {
            return CreateLine(writer =>
            {
                writer.WriteLength(commands.Count);
                foreach (Command command in commands)
                {
                    command.Write(writer);
                }
            });
        }

        /// <summary>
        /// Null when the line is terminal text. Otherwise returns each decoded command; an encoding failure follows
        /// the commands before it and ends the batch.
        /// </summary>
        public static List<Result>? ReadCommands(string line)
        {
            return ReadCommands(line, 0, line.Length);
        }

        public static List<Result>? ReadCommands(string text, int start, int end)
        {
            if (!FindBody(text, start, end, out int bodyStart, out int bodyEnd))
            {
                return null;
            }

            TermbaseReader reader;
            try
            {
                reader = Open(text, bodyStart, bodyEnd);
            }
            catch (TerminalCommandException error)
            {
                return new List<Result> { new Result(error) };
            }

            int count;
            try
            {
                count = reader.ReadLength();
            }
            catch (DecodeException error)
            {
                return new List<Result> { new Result(CreateEncodingError(error)) };
            }

            var results = new List<Result>(Math.Min(count, reader.UnreadLength));
            for (int index = 0; index < count; index++)
            {
                try
                {
                    results.Add(new Result(Command.Read(reader)));
                }
                catch (DecodeException error)
                {
                    results.Add(new Result(CreateEncodingError(error)));
                    return results;
                }
            }

            try
            {
                reader.VerifyEnd();
            }
            catch (DecodeException error)
            {
                results.Add(new Result(CreateEncodingError(error)));
            }
            return results;
        }

        public static string WriteResponse(Response response)
        {
            return CreateLine(response.Write);
        }

        /// <summary>Null when the line is terminal text.</summary>
        public static Response? ReadResponse(string line)
        {
            if (!FindBody(line, 0, line.Length, out int bodyStart, out int bodyEnd))
            {
                return null;
            }

            TermbaseReader reader = Open(line, bodyStart, bodyEnd);
            try
            {
                Response response = Response.Read(reader);
                reader.VerifyEnd();
                return response;
            }
            catch (DecodeException error)
            {
                throw CreateEncodingError(error);
            }
        }

        public static string DescribeFailure(
            int index,
            Command? command,
            TerminalCommandException error
        )
        {
            string location =
                command == null
                    ? $"terminal extension: command {index}"
                    : $"terminal extension: command {index} ({GetName(command)})";
            return location + ": " + error.Message;
        }

        public static string GetName(Command command)
        {
            switch (command)
            {
                case Command.Hello _:
                    return "hello";
                case Command.Size _:
                    return "size";
                case Command.TextSize _:
                    return "text_size";
                case Command.Resize _:
                    return "resize";
                case Command.Maximize _:
                    return "maximize";
                case Command.Restore _:
                    return "restore";
                case Command.Move _:
                    return "move";
                case Command.Title _:
                    return "title";
                case Command.Dock _:
                    return "dock";
                case Command.RemoveLines _:
                    return "remove_lines";
                case Command.ReplaceLine _:
                    return "replace_line";
                case Command.ScrollLock _:
                    return "scroll_lock";
                case Command.Palette _:
                    return "palette";
                case Command.Canvas _:
                    return "canvas";
                case Command.Frame _:
                    return "frame";
                case Command.Patch _:
                    return "patch";
                case Command.Fill _:
                    return "fill";
                case Command.Image _:
                    return "image";
                case Command.Blit _:
                    return "blit";
                case Command.ColumnBatch _:
                    return "columns";
                case Command.SpanBatch _:
                    return "spans";
                case Command.LineBatch _:
                    return "lines";
                case Command.Present _:
                    return "present";
                case Command.Destroy _:
                    return "destroy";
                default:
                    throw new ArgumentException("unknown command", nameof(command));
            }
        }

        private static string CreateLine(Action<TermbaseWriter> write)
        {
            var writer = new TermbaseWriter();
            writer.Minor = Minor;
            writer.WriteVaruint(Minor);
            write(writer);
            return Prefix + writer + Suffix;
        }

        private static TermbaseReader Open(string text, int start, int end)
        {
            var reader = new TermbaseReader(text, start, end);
            ulong minor;
            try
            {
                minor = reader.ReadVaruint();
            }
            catch (DecodeException error)
            {
                throw CreateEncodingError(error);
            }
            if (minor > Minor)
            {
                throw new TerminalCommandException(
                    $"the line is written with terminal-extension 1.{minor}; this terminal reads up to 1.{Minor}"
                );
            }
            reader.Minor = (ushort)minor;
            return reader;
        }

        private static TerminalCommandException CreateEncodingError(DecodeException error)
        {
            return new TerminalCommandException(
                "the line isn't valid termbase text: " + error.Message
            );
        }

        private static bool FindBody(
            string text,
            int start,
            int end,
            out int bodyStart,
            out int bodyEnd
        )
        {
            bodyStart = 0;
            bodyEnd = 0;
            if (
                end - start >= Probe.Length
                && string.CompareOrdinal(text, start, Probe, 0, Probe.Length) == 0
            )
            {
                start += Probe.Length;
            }
            if (
                end - start < Prefix.Length + 1
                || text[end - 1] != Suffix
                || string.CompareOrdinal(text, start, Prefix, 0, Prefix.Length) != 0
            )
            {
                return false;
            }
            bodyStart = start + Prefix.Length;
            bodyEnd = end - 1;
            return true;
        }
    }
}

#nullable enable
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using Typecast.Binary.Errors;
using Typecast.Termbase;
using Typecast.Termbase.Read;
using Typecast.Termbase.Write;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// One printed terminal extension line: <c>ESC ] gb ;</c>, the header, <c>|</c>, the numbers, <c>|</c>, the
    /// strings, then BEL. The header is the schema minor, the compression and the count of commands, decimal and
    /// separated by commas. With compression 1 the header adds a count of bytes, the numbers are empty and the
    /// strings are the commands in the binary codec, compressed as raw DEFLATE and packed 15 bits per termbase unit.
    /// A response line carries one response with compression 0.
    /// </summary>
    public static class CommandBatch
    {
        public const ushort Minor = 0;
        public const string Prefix = "\u001b]gb;";
        public const char Suffix = '\u0007';
        public const uint Version = 1;

        private const ulong NoCompression = 0;
        private const ulong DeflateCompression = 1;
        private const char Separator = '|';

        /// <summary>
        /// Bytes a compressed batch may inflate to, so a short line can't claim more memory than images and the scene
        /// may use.
        /// </summary>
        private const int InflatedLimit = SceneModel.MemoryLimit;

        /// <summary>Command names by variant index, as failures and logs show them.</summary>
        private static readonly string[] Names =
        {
            "hello",
            "size",
            "text_size",
            "resize",
            "maximize",
            "restore",
            "move",
            "title",
            "dock",
            "remove_lines",
            "replace_line",
            "scroll_lock",
            "begin",
            "commit",
            "palette",
            "image",
            "frame",
            "patch",
            "fill",
            "blit",
            "columns",
            "spans",
            "lines",
            "destroy_image",
            "scene",
            "scene_area",
            "camera",
            "show",
            "destroy_scene",
            "sprite",
            "rectangle",
            "circle",
            "polygon",
            "segment",
            "text",
            "tilemap",
            "place",
            "rotate",
            "scale",
            "order",
            "tint",
            "visibility",
            "set_sprite",
            "set_text",
            "set_tiles",
            "destroy_object",
            "fade",
            "flash",
            "level_camera",
            "wall",
            "plane",
            "billboard",
            "background",
            "light",
            "place_batch",
            "level_place_batch",
            "mesh",
            "space_place_batch",
            "pivot",
            "shaded_image",
        };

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

        /// <summary>
        /// The request line of a <c>user_input</c> prompt, from <see cref="Prefix"/> to the first <see cref="Suffix"/>
        /// after it; null for a prompt without one.
        /// </summary>
        public static string? FindPromptLine(string prompt)
        {
            int start = prompt.IndexOf(Prefix, StringComparison.Ordinal);
            if (start < 0)
            {
                return null;
            }
            int end = prompt.IndexOf(Suffix, start);
            return end < 0 ? null : prompt.Substring(start, end + 1 - start);
        }

        public static string WriteCommands(IReadOnlyList<Command> commands)
        {
            var writer = new TermbaseWriter { Minor = Minor };
            foreach (Command command in commands)
            {
                CommandCodec.Write(writer, command);
            }
            return CreateLine(commands.Count, writer);
        }

        /// <summary>Null for terminal text. An encoding failure ends the batch after an error result.</summary>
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

            ulong[] header;
            TermbaseReader reader;
            try
            {
                reader = Open(text.Substring(bodyStart, bodyEnd - bodyStart), out header);
            }
            catch (TerminalCommandException error)
            {
                return new List<Result> { new Result(error) };
            }

            switch (header[0])
            {
                case NoCompression when header.Length == 2:
                    return ReadTermbaseCommands(header[1], reader);
                case DeflateCompression when header.Length == 3:
                    return ReadDeflateCommands(header[1], header[2], reader);
                case NoCompression:
                case DeflateCompression:
                    return new List<Result> { new Result(CreateHeaderLengthError(header[0])) };
                default:
                    return new List<Result> { new Result(CreateCompressionError(header[0])) };
            }
        }

        public static string WriteResponse(Response response)
        {
            var writer = new TermbaseWriter { Minor = Minor };
            ResponseCodec.Write(writer, response);
            return CreateLine(1, writer);
        }

        public static Response? ReadResponse(string line)
        {
            if (!FindBody(line, 0, line.Length, out int bodyStart, out int bodyEnd))
            {
                return null;
            }

            TermbaseReader reader = Open(
                line.Substring(bodyStart, bodyEnd - bodyStart),
                out ulong[] header
            );
            if (header[0] != NoCompression)
            {
                throw CreateCompressionError(header[0]);
            }
            if (header.Length != 2)
            {
                throw CreateHeaderLengthError(header[0]);
            }
            ulong count = header[1];
            if (count != 1)
            {
                throw new TerminalCommandException(
                    $"a response line carries 1 response, not {count.ToString(CultureInfo.InvariantCulture)}"
                );
            }
            try
            {
                Response response = ResponseCodec.Read(reader);
                reader.VerifyEnd();
                return response;
            }
            catch (DecodeException error)
            {
                throw CreateEncodingError(error);
            }
            catch (FieldException error)
            {
                throw CreateFieldError(error);
            }
        }

        /// <summary>Without the failing command, the command the error names.</summary>
        public static string DescribeFailure(
            int index,
            Command? command,
            TerminalCommandException error
        )
        {
            string? name = command == null ? error.Command : GetName(command);
            string location =
                name == null
                    ? $"terminal extension: command {index}"
                    : $"terminal extension: command {index} ({name})";
            return location + ": " + error.Message;
        }

        public static string GetName(Command command)
        {
            return Names[GetIndex(command)];
        }

        public static string? FindName(uint index)
        {
            return index < Names.Length ? Names[index] : null;
        }

        public static uint GetIndex(Command command)
        {
            switch (command)
            {
                case Command.Hello _:
                    return 0;
                case Command.Size _:
                    return 1;
                case Command.TextSize _:
                    return 2;
                case Command.Resize _:
                    return 3;
                case Command.Maximize _:
                    return 4;
                case Command.Restore _:
                    return 5;
                case Command.Move _:
                    return 6;
                case Command.Title _:
                    return 7;
                case Command.Dock _:
                    return 8;
                case Command.RemoveLines _:
                    return 9;
                case Command.ReplaceLine _:
                    return 10;
                case Command.ScrollLock _:
                    return 11;
                case Command.Begin _:
                    return 12;
                case Command.Commit _:
                    return 13;
                case Command.Palette _:
                    return 14;
                case Command.Image _:
                    return 15;
                case Command.Frame _:
                    return 16;
                case Command.Patch _:
                    return 17;
                case Command.Fill _:
                    return 18;
                case Command.Blit _:
                    return 19;
                case Command.ColumnBatch _:
                    return 20;
                case Command.SpanBatch _:
                    return 21;
                case Command.LineBatch _:
                    return 22;
                case Command.DestroyImage _:
                    return 23;
                case Command.Scene _:
                    return 24;
                case Command.SceneArea _:
                    return 25;
                case Command.Camera _:
                    return 26;
                case Command.Show _:
                    return 27;
                case Command.DestroyScene _:
                    return 28;
                case Command.Sprite _:
                    return 29;
                case Command.Rectangle _:
                    return 30;
                case Command.Circle _:
                    return 31;
                case Command.Polygon _:
                    return 32;
                case Command.Segment _:
                    return 33;
                case Command.Text _:
                    return 34;
                case Command.Tilemap _:
                    return 35;
                case Command.Place _:
                    return 36;
                case Command.Rotate _:
                    return 37;
                case Command.Scale _:
                    return 38;
                case Command.Order _:
                    return 39;
                case Command.Tint _:
                    return 40;
                case Command.Visibility _:
                    return 41;
                case Command.SetSprite _:
                    return 42;
                case Command.SetText _:
                    return 43;
                case Command.SetTiles _:
                    return 44;
                case Command.DestroyObject _:
                    return 45;
                case Command.Fade _:
                    return 46;
                case Command.Flash _:
                    return 47;
                case Command.LevelCamera _:
                    return 48;
                case Command.Wall _:
                    return 49;
                case Command.Plane _:
                    return 50;
                case Command.Billboard _:
                    return 51;
                case Command.Background _:
                    return 52;
                case Command.Light _:
                    return 53;
                case Command.PlaceBatch _:
                    return 54;
                case Command.LevelPlaceBatch _:
                    return 55;
                case Command.Mesh _:
                    return 56;
                case Command.SpacePlaceBatch _:
                    return 57;
                case Command.Pivot _:
                    return 58;
                case Command.ShadedImage _:
                    return 59;
                default:
                    throw new ArgumentException("unknown command", nameof(command));
            }
        }

        private static List<Result> ReadTermbaseCommands(ulong count, TermbaseReader reader)
        {
            var results = new List<Result>((int)Math.Min(count, (ulong)reader.UnreadValues));
            for (ulong index = 0; index < count; index++)
            {
                try
                {
                    results.Add(new Result(CommandCodec.Read(reader)));
                }
                catch (DecodeException error)
                {
                    results.Add(new Result(CreateEncodingError(error)));
                    return results;
                }
                catch (FieldException error)
                {
                    results.Add(new Result(CreateFieldError(error)));
                    return results;
                }
            }

            try
            {
                reader.VerifyEnd();
            }
            catch (FieldException error)
            {
                results.Add(new Result(CreateFieldError(error)));
            }
            return results;
        }

        private static List<Result> ReadDeflateCommands(
            ulong count,
            ulong byteCount,
            TermbaseReader termbase
        )
        {
            if (termbase.UnreadValues > 0)
            {
                return new List<Result>
                {
                    new Result(
                        new TerminalCommandException(
                            "a compressed batch has no numbers after its header"
                        )
                    ),
                };
            }

            byte[] deflateStream;
            try
            {
                deflateStream = termbase.ReadPackedBytes((int)Math.Min(byteCount, int.MaxValue));
                termbase.VerifyEnd();
            }
            catch (DecodeException error)
            {
                return new List<Result> { new Result(CreateEncodingError(error)) };
            }
            catch (FieldException error)
            {
                return new List<Result> { new Result(CreateFieldError(error)) };
            }

            byte[] bytes;
            try
            {
                bytes = Inflate(deflateStream);
            }
            catch (TerminalCommandException error)
            {
                return new List<Result> { new Result(error) };
            }

            var reader = new Typecast.Binary.Read.BinaryReader(bytes) { Minor = termbase.Minor };
            var results = new List<Result>();
            try
            {
                int batchCount = reader.ReadLength();
                if ((ulong)batchCount != count)
                {
                    return new List<Result>
                    {
                        new Result(
                            new TerminalCommandException(
                                $"the header names {count.ToString(CultureInfo.InvariantCulture)} commands; the compressed batch has {batchCount.ToString(CultureInfo.InvariantCulture)}"
                            )
                        ),
                    };
                }
                for (int index = 0; index < batchCount; index++)
                {
                    results.Add(new Result(CommandCodec.Read(reader)));
                }
                reader.VerifyEnd();
            }
            catch (DecodeException error)
            {
                results.Add(
                    new Result(
                        new TerminalCommandException(
                            "the compressed batch isn't valid binary data: " + error.Message
                        )
                    )
                );
            }
            return results;
        }

        private static byte[] Inflate(byte[] deflateStream)
        {
            using var output = new MemoryStream();
            try
            {
                using var deflate = new DeflateStream(
                    new MemoryStream(deflateStream),
                    CompressionMode.Decompress
                );
                var buffer = new byte[81920];
                int read;
                while ((read = deflate.Read(buffer, 0, buffer.Length)) > 0)
                {
                    if (output.Length + read > InflatedLimit)
                    {
                        throw new TerminalCommandException(
                            $"the compressed batch inflates to more than {InflatedLimit} bytes"
                        );
                    }
                    output.Write(buffer, 0, read);
                }
            }
            catch (InvalidDataException)
            {
                throw new TerminalCommandException("the compressed batch isn't valid DEFLATE data");
            }
            return output.ToArray();
        }

        private static string CreateLine(int count, TermbaseWriter writer)
        {
            return Prefix
                + Minor.ToString(CultureInfo.InvariantCulture)
                + ","
                + NoCompression.ToString(CultureInfo.InvariantCulture)
                + ","
                + count.ToString(CultureInfo.InvariantCulture)
                + Separator
                + writer.Values
                + Separator
                + writer.Buffer
                + Suffix;
        }

        /// <summary>
        /// A reader of the numbers and strings of <paramref name="body"/>; <paramref name="header"/> is the
        /// compression and the counts after the minor.
        /// </summary>
        private static TermbaseReader Open(string body, out ulong[] header)
        {
            int valuesStart = body.IndexOf(Separator);
            int bufferStart = valuesStart < 0 ? -1 : body.IndexOf(Separator, valuesStart + 1);
            if (bufferStart < 0)
            {
                throw new TerminalCommandException(
                    "the line isn't a header, numbers and strings separated by `|`"
                );
            }

            string headerText = body.Substring(0, valuesStart);
            string[] texts = headerText.Split(',');
            var parts = new ulong[texts.Length];
            for (int index = 0; index < texts.Length; index++)
            {
                if (
                    texts[index].Length == 0
                    || texts[index][0] < '0'
                    || texts[index][0] > '9'
                    || !ulong.TryParse(
                        texts[index],
                        NumberStyles.None,
                        CultureInfo.InvariantCulture,
                        out parts[index]
                    )
                )
                {
                    throw CreateHeaderError(headerText);
                }
            }
            if (parts.Length != 3 && parts.Length != 4)
            {
                throw CreateHeaderError(headerText);
            }
            if (parts[0] > Minor)
            {
                throw new TerminalCommandException(
                    $"the line is written with terminal-extension 1.{parts[0]}; this terminal reads up to 1.{Minor}"
                );
            }

            ulong minor = parts[0];
            header = new ulong[parts.Length - 1];
            Array.Copy(parts, 1, header, 0, header.Length);
            return new TermbaseReader(
                body.Substring(valuesStart + 1, bufferStart - valuesStart - 1),
                body.Substring(bufferStart + 1)
            )
            {
                Minor = (ushort)minor,
            };
        }

        private static TerminalCommandException CreateHeaderError(string header)
        {
            return new TerminalCommandException(
                $"the header \"{header}\" isn't the minor, the compression and a count"
            );
        }

        private static TerminalCommandException CreateHeaderLengthError(ulong compression)
        {
            return new TerminalCommandException(
                $"a header with compression {compression.ToString(CultureInfo.InvariantCulture)} has {(compression == NoCompression ? 3 : 4)} numbers"
            );
        }

        private static TerminalCommandException CreateCompressionError(ulong compression)
        {
            return new TerminalCommandException(
                $"compression {compression} isn't 0 (none) or 1 (DEFLATE)"
            );
        }

        private static TerminalCommandException CreateFieldError(FieldException error)
        {
            return new TerminalCommandException(
                error.Message,
                error.Variant == null ? null : FindName(error.Variant.Value)
            );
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

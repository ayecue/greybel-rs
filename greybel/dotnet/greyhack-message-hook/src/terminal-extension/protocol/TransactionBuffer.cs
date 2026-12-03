#nullable enable
using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    public enum TransactionStepKind
    {
        Execute,

        /// <summary>The open transaction collected the command, or discarded it past the memory limit.</summary>
        Collect,

        /// <summary>Executes <see cref="TransactionStep.Commands"/> in order, then reports the result with their failures.</summary>
        Apply,

        /// <summary>Reports a transaction that commitTarget without executing anything.</summary>
        Report,
    }

    public readonly struct TransactionStep
    {
        public readonly TransactionStepKind Kind;
        public readonly IReadOnlyList<Command> Commands;
        public readonly TransactionResult? Result;

        public TransactionStep(
            TransactionStepKind kind,
            IReadOnlyList<Command> commands,
            TransactionResult? result
        )
        {
            Kind = kind;
            Commands = commands;
            Result = result;
        }
    }

    /// <summary>
    /// The transaction a program's terminal collects commands for, between <c>Begin</c> and <c>Commit</c>, as
    /// greybel-terminal-extension's <c>TransactionBuffer</c>; both run <c>fixtures/transactions.json</c>.
    /// </summary>
    public sealed class TransactionBuffer
    {
        public static readonly TimeSpan TimeLimit = TimeSpan.FromSeconds(30);

        private OpenTransaction? open;

        public bool IsOpen()
        {
            return open != null;
        }

        /// <summary>Discards the open transaction when it began <see cref="TimeLimit"/> or longer before <paramref name="now"/>.</summary>
        public TransactionResult? Expire(TimeSpan now)
        {
            if (open == null || now - open.Start < TimeLimit)
            {
                return null;
            }

            TransactionResult result = open.End(TransactionStatus.Abandoned);
            open = null;
            return result;
        }

        /// <param name="memory">Bytes of the canvas and image buffers, which the collected commands count toward.</param>
        public TransactionStep Receive(Command command, TimeSpan now, long memory)
        {
            switch (command)
            {
                case Command.Begin begin:
                {
                    if (open != null && open.Transaction == begin.Transaction)
                    {
                        return Create(TransactionStepKind.Collect, null);
                    }
                    OpenTransaction? previous = open;
                    open = new OpenTransaction(begin.Transaction, now);
                    return previous == null
                        ? Create(TransactionStepKind.Collect, null)
                        : Create(
                            TransactionStepKind.Report,
                            previous.End(TransactionStatus.Abandoned)
                        );
                }
                case Command.Commit commit:
                {
                    if (open == null || open.Transaction != commit.Transaction)
                    {
                        return Create(
                            TransactionStepKind.Report,
                            new TransactionResult(
                                commit.Transaction,
                                TransactionStatus.Incomplete,
                                0,
                                Array.Empty<Failure>()
                            )
                        );
                    }

                    OpenTransaction commitTarget = open;
                    open = null;
                    if (commitTarget.IsOverLimit)
                    {
                        return Create(
                            TransactionStepKind.Report,
                            commitTarget.End(TransactionStatus.OverLimit)
                        );
                    }
                    if (commitTarget.ArrivalCount != commit.CommandCount)
                    {
                        return Create(
                            TransactionStepKind.Report,
                            commitTarget.End(TransactionStatus.Incomplete)
                        );
                    }
                    return new TransactionStep(
                        TransactionStepKind.Apply,
                        commitTarget.Commands,
                        commitTarget.End(TransactionStatus.Applied)
                    );
                }
                default:
                    if (open == null || !DrawingCommandList.Contains(command))
                    {
                        return new TransactionStep(
                            TransactionStepKind.Execute,
                            new[] { command },
                            null
                        );
                    }
                    open.Add(command, memory);
                    return Create(TransactionStepKind.Collect, null);
            }
        }

        /// <summary>The program commitTarget: the open transaction is discarded without a result.</summary>
        public void Clear()
        {
            open = null;
        }

        /// <summary>
        /// Bytes of the command's lists while a transaction collects it: 2 per pixel, 4 per number of the other
        /// lists' items.
        /// </summary>
        public static long GetMemory(Command command)
        {
            const long Pixel = 2;
            const long Number = 4;

            switch (command)
            {
                case Command.Palette palette:
                    return palette.Colors.Count * Number;
                case Command.Frame frame:
                    return frame.Pixels.Count * Pixel;
                case Command.Patch patch:
                    return patch.Pixels.Count * Pixel;
                case Command.Image image:
                    return image.Pixels.Count * Pixel;
                case Command.LightTable table:
                    return table.Entries.Count * Pixel;
                case Command.ColumnBatch columns:
                    return columns.Columns.Count * 7 * Number;
                case Command.SpanBatch spans:
                    return spans.Spans.Count * 8 * Number;
                case Command.LineBatch lines:
                    return lines.Lines.Count * 5 * Number;
                default:
                    return 0;
            }
        }

        private static TransactionStep Create(TransactionStepKind kind, TransactionResult? result)
        {
            return new TransactionStep(kind, Array.Empty<Command>(), result);
        }

        private sealed class OpenTransaction
        {
            public readonly uint Transaction;
            public readonly TimeSpan Start;
            public List<Command> Commands = new List<Command>();
            public uint ArrivalCount;
            public bool IsOverLimit;
            private long memory;

            public OpenTransaction(uint transaction, TimeSpan start)
            {
                Transaction = transaction;
                Start = start;
            }

            public void Add(Command command, long layerMemory)
            {
                ArrivalCount = unchecked(ArrivalCount + 1);
                if (IsOverLimit)
                {
                    return;
                }

                memory += GetMemory(command);
                if (layerMemory + memory > CanvasLayer.MemoryLimit)
                {
                    IsOverLimit = true;
                    Commands = new List<Command>();
                    memory = 0;
                    return;
                }
                Commands.Add(command);
            }

            public TransactionResult End(TransactionStatus status)
            {
                return new TransactionResult(
                    Transaction,
                    status,
                    ArrivalCount,
                    Array.Empty<Failure>()
                );
            }
        }
    }
}

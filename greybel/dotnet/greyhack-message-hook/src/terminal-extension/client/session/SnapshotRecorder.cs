using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The records of a terminal from the program's <c>Hello</c> on, as Greybel's simulator records them too (Rust's
    /// <c>SnapshotRecorder</c>; both run <c>tests/fixtures/snapshots.json</c>): key presses, keys down, failed
    /// commands, transaction results and truncated updates, and when a snapshot of them goes to the program's input.
    /// Times are milliseconds on the terminal's clock. Used on Unity's main thread.
    /// </summary>
    public sealed class SnapshotRecorder
    {
        /// <summary>Milliseconds a record stays in snapshots.</summary>
        public const uint Window = 1000;
        private const int PressLimit = 64;
        private const int FailureLimit = 16;
        private const int TransactionLimit = 16;

        private readonly History<KeyPress> presses = new History<KeyPress>(PressLimit);
        private readonly History<FailureEntry> failures = new History<FailureEntry>(FailureLimit);
        private readonly History<TransactionResult> transactions = new History<TransactionResult>(
            TransactionLimit
        );
        private readonly List<ushort> keyDown = new List<ushort>();
        private uint pressCount;
        private uint failureCount;
        private uint truncationCount;
        private bool isChanged;
        private bool isPromptShown;
        private TerminalState? pushedState;

        /// <summary>Counts the records and prompt responses so far, so a reader can tell that something happened.</summary>
        public uint ChangeCount { get; private set; }

        /// <summary>A key went down: a press, and a key down until <see cref="RecordRelease"/>.</summary>
        public void RecordPress(ushort key, uint time)
        {
            pressCount = unchecked(pressCount + 1);
            presses.Push(new KeyPress(pressCount, key, time), time);
            if (!keyDown.Contains(key))
            {
                keyDown.Add(key);
            }
            MarkChange();
        }

        public void RecordRelease(ushort key)
        {
            if (keyDown.Remove(key))
            {
                MarkChange();
            }
        }

        /// <summary>The terminal lost focus, so it gets no key releases.</summary>
        public void ClearKeyDown()
        {
            if (keyDown.Count > 0)
            {
                keyDown.Clear();
                MarkChange();
            }
        }

        public bool IsDown(ushort key)
        {
            return keyDown.Contains(key);
        }

        /// <param name="kind">The failed command's variant index.</param>
        public void RecordFailure(uint kind, uint time)
        {
            failureCount = unchecked(failureCount + 1);
            failures.Push(new FailureEntry(failureCount, kind), time);
            MarkChange();
        }

        public void RecordTransaction(TransactionResult result, uint time)
        {
            transactions.Push(result, time);
            MarkChange();
        }

        public void RecordTruncation()
        {
            truncationCount = unchecked(truncationCount + 1);
            MarkChange();
        }

        /// <summary>A <c>user_input</c> prompt waits for its text: input written now would become that text.</summary>
        public void ShowPrompt()
        {
            isPromptShown = true;
        }

        /// <summary>
        /// The prompt got its text. Grey Hack emptied the program's input for it, so the next push goes out even without
        /// a change.
        /// </summary>
        public void FinishPrompt()
        {
            isPromptShown = false;
            MarkChange();
        }

        /// <summary>
        /// Whether <see cref="TakePush"/> would return a snapshot: a record or <paramref name="state"/> changed since the
        /// last snapshot and no prompt is shown.
        /// </summary>
        public bool HasPush(TerminalState state)
        {
            return !isPromptShown && (isChanged || !pushedState.Equals(state));
        }

        /// <summary>
        /// The snapshot to write to the program's input: when a record or <paramref name="state"/> changed since the
        /// last snapshot and no prompt is shown; null otherwise. Records expiring alone change nothing.
        /// </summary>
        public Response.Snapshot TakePush(TerminalState state, uint time)
        {
            if (!HasPush(state))
            {
                return null;
            }
            return CreateSnapshot(state, time);
        }

        /// <summary>The snapshot of now, such as the response to <c>Hello</c>.</summary>
        public Response.Snapshot CreateSnapshot(TerminalState state, uint time)
        {
            isChanged = false;
            pushedState = state;
            return new Response.Snapshot(
                CommandLine.Version,
                time,
                state.Width,
                state.Height,
                state.TextWidth,
                state.TextHeight,
                state.Dock,
                keyDown.ToArray(),
                new KeyHistory(
                    presses.Read(time, out bool isPressHistoryTruncated),
                    isPressHistoryTruncated
                ),
                new FailureHistory(
                    failures.Read(time, out bool isFailureHistoryTruncated),
                    isFailureHistoryTruncated
                ),
                new TransactionHistory(
                    transactions.Read(time, out bool isTransactionHistoryTruncated),
                    isTransactionHistoryTruncated
                ),
                truncationCount,
                state.Memory
            );
        }

        private void MarkChange()
        {
            isChanged = true;
            ChangeCount = unchecked(ChangeCount + 1);
        }

        /// <summary>The entries of the last <see cref="Window"/> milliseconds, at most a limit, with their times.</summary>
        private sealed class History<T>
        {
            private readonly Queue<KeyValuePair<T, uint>> entries =
                new Queue<KeyValuePair<T, uint>>();
            private readonly int limit;

            /// <summary>The time of the newest entry removed for the limit.</summary>
            private uint? missingTime;

            public History(int limit)
            {
                this.limit = limit;
            }

            public void Push(T value, uint time)
            {
                entries.Enqueue(new KeyValuePair<T, uint>(value, time));
                while (entries.Count > limit)
                {
                    missingTime = entries.Dequeue().Value;
                }
            }

            public List<T> Read(uint time, out bool isTruncated)
            {
                while (entries.Count > 0 && !IsRecent(entries.Peek().Value, time))
                {
                    entries.Dequeue();
                }
                if (missingTime.HasValue && !IsRecent(missingTime.Value, time))
                {
                    missingTime = null;
                }
                isTruncated = missingTime.HasValue;
                var values = new List<T>(entries.Count);
                foreach (KeyValuePair<T, uint> entry in entries)
                {
                    values.Add(entry.Key);
                }
                return values;
            }

            private static bool IsRecent(uint entryTime, uint time)
            {
                return unchecked(time - entryTime) < Window;
            }
        }
    }
}

using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Mirrors Rust's SnapshotRecorder and tests/fixtures/snapshots.json. Unity's main thread only.</summary>
    public sealed class SnapshotRecorder
    {
        public const uint WindowMilliseconds = 1000;
        private const int PressLimit = 64;
        private const int FailureLimit = 16;
        private const int TransactionLimit = 16;

        private readonly History<KeyPress> presses = new History<KeyPress>(PressLimit);
        private readonly History<FailureEntry> failures = new History<FailureEntry>(FailureLimit);
        private readonly History<TransactionResult> transactions = new History<TransactionResult>(
            TransactionLimit
        );
        private readonly List<ushort> activeKeys = new List<ushort>();
        private uint pressCount;
        private uint failureCount;
        private uint truncationCount;
        private bool hasChange;
        private bool hasPrompt;
        private TerminalState? lastSnapshotState;

        public uint ChangeCount { get; private set; }

        public void RecordPress(ushort key, uint time)
        {
            pressCount = unchecked(pressCount + 1);
            presses.Push(new KeyPress(pressCount, key, time), time);
            if (!activeKeys.Contains(key))
            {
                activeKeys.Add(key);
            }
            MarkChange();
        }

        public void RecordRelease(ushort key)
        {
            if (activeKeys.Remove(key))
            {
                MarkChange();
            }
        }

        /// <summary>The terminal lost focus, so it gets no key releases.</summary>
        public void ClearActiveKeys()
        {
            if (activeKeys.Count > 0)
            {
                activeKeys.Clear();
                MarkChange();
            }
        }

        public bool IsActive(ushort key)
        {
            return activeKeys.Contains(key);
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
            hasPrompt = true;
        }

        /// <summary>
        /// The prompt got its text. Grey Hack emptied the program's input for it, so the next push goes out even without
        /// a change.
        /// </summary>
        public void FinishPrompt()
        {
            hasPrompt = false;
            MarkChange();
        }

        public bool HasPush(TerminalState state)
        {
            return !hasPrompt && (hasChange || !lastSnapshotState.Equals(state));
        }

        /// <summary>Record expiry alone does not create a push.</summary>
        public Response.Snapshot TakePush(TerminalState state, uint time)
        {
            if (!HasPush(state))
            {
                return null;
            }
            return CreateSnapshot(state, time);
        }

        public Response.Snapshot CreateSnapshot(TerminalState state, uint time)
        {
            hasChange = false;
            lastSnapshotState = state;
            return new Response.Snapshot(
                CommandBatch.Version,
                time,
                state.Width,
                state.Height,
                state.TextWidth,
                state.TextHeight,
                state.Dock,
                activeKeys.ToArray(),
                new KeyHistory(
                    presses.Read(time, out bool hasPressHistoryTruncation),
                    hasPressHistoryTruncation
                ),
                new FailureHistory(
                    failures.Read(time, out bool hasFailureHistoryTruncation),
                    hasFailureHistoryTruncation
                ),
                new TransactionHistory(
                    transactions.Read(time, out bool hasTransactionHistoryTruncation),
                    hasTransactionHistoryTruncation
                ),
                truncationCount,
                state.Memory
            );
        }

        private void MarkChange()
        {
            hasChange = true;
            ChangeCount = unchecked(ChangeCount + 1);
        }

        private sealed class History<T>
        {
            private readonly Queue<KeyValuePair<T, uint>> entries =
                new Queue<KeyValuePair<T, uint>>();
            private readonly int limit;

            private uint? latestOverflowEntryTime;

            public History(int limit)
            {
                this.limit = limit;
            }

            public void Push(T value, uint time)
            {
                entries.Enqueue(new KeyValuePair<T, uint>(value, time));
                while (entries.Count > limit)
                {
                    latestOverflowEntryTime = entries.Dequeue().Value;
                }
            }

            public List<T> Read(uint time, out bool hasTruncation)
            {
                while (entries.Count > 0 && !IsRecent(entries.Peek().Value, time))
                {
                    entries.Dequeue();
                }
                if (
                    latestOverflowEntryTime.HasValue
                    && !IsRecent(latestOverflowEntryTime.Value, time)
                )
                {
                    latestOverflowEntryTime = null;
                }
                hasTruncation = latestOverflowEntryTime.HasValue;
                var values = new List<T>(entries.Count);
                foreach (KeyValuePair<T, uint> entry in entries)
                {
                    values.Add(entry.Key);
                }
                return values;
            }

            private static bool IsRecent(uint entryTime, uint time)
            {
                return unchecked(time - entryTime) < WindowMilliseconds;
            }
        }
    }
}

using System;
using System.Collections.Generic;
using System.Threading;

namespace GreyHackMessageHook.TerminalExtension
{
    public readonly struct TerminalState
    {
        public readonly uint Width;
        public readonly uint Height;
        public readonly uint TextWidth;
        public readonly uint TextHeight;
        public readonly DockSide Dock;
        public readonly uint Memory;

        public TerminalState(
            uint width,
            uint height,
            uint textWidth,
            uint textHeight,
            DockSide dock,
            uint memory
        )
        {
            Width = width;
            Height = height;
            TextWidth = textWidth;
            TextHeight = textHeight;
            Dock = dock;
            Memory = memory;
        }
    }

    public sealed class KeyCapture
    {
        private const int FailureLimit = 16;
        private const int PressLimit = 64;

        private readonly RecordQueue<string> presses = new RecordQueue<string>();
        private readonly RecordQueue<Failure> failures = new RecordQueue<Failure>();
        private bool isActive;
        private uint snapshotNumber;
        private uint request;
        private uint snapshotRequest;
        private bool isSnapshotRequested;
        private Record<bool> truncation;
        private string pressedKey;
        private TerminalState? lastState;
        private string lastPressedKey;

        public bool IsActive()
        {
            return Volatile.Read(ref isActive);
        }

        public bool HasSnapshotRequest()
        {
            return isSnapshotRequested;
        }

        public void SetActive(bool active)
        {
            if (isActive == active)
            {
                return;
            }

            Volatile.Write(ref isActive, active);
            isSnapshotRequested = false;
            presses.Clear();
            failures.Clear();
            truncation = null;
            pressedKey = null;
            lastState = null;
            lastPressedKey = null;
        }

        public void RequestSnapshot(uint request, uint acknowledgement)
        {
            if (!isActive)
            {
                return;
            }

            acknowledgement = Math.Min(acknowledgement, snapshotNumber);
            presses.Acknowledge(acknowledgement);
            failures.Acknowledge(acknowledgement);
            if (
                truncation != null
                && truncation.SnapshotNumber.HasValue
                && truncation.SnapshotNumber.Value <= acknowledgement
            )
            {
                truncation = null;
            }

            this.request = Math.Max(this.request, request);
            isSnapshotRequested = true;
        }

        public bool RecordKey(string key)
        {
            if (!isActive)
            {
                return false;
            }

            if (key.Length == 0)
            {
                pressedKey = null;
                return true;
            }

            if (pressedKey != key)
            {
                presses.Push(key, PressLimit);
            }
            pressedKey = key;
            return true;
        }

        public void RecordFailure(string kind, string message)
        {
            if (isActive)
            {
                failures.Push(new Failure(kind, message), FailureLimit);
            }
        }

        public void RecordTruncation()
        {
            if (isActive)
            {
                truncation = new Record<bool> { Value = true };
            }
        }

        public Response.Snapshot CreateSnapshot(TerminalState state)
        {
            if (!isSnapshotRequested)
            {
                return null;
            }

            bool hasRecords =
                presses.HasUnsent()
                || failures.HasUnsent()
                || (truncation != null && !truncation.SnapshotNumber.HasValue);
            if (
                !hasRecords
                && request == snapshotRequest
                && Nullable.Equals(lastState, state)
                && lastPressedKey == pressedKey
            )
            {
                return null;
            }

            snapshotNumber = unchecked(snapshotNumber + 1);
            isSnapshotRequested = false;
            snapshotRequest = request;
            presses.Assign(snapshotNumber);
            failures.Assign(snapshotNumber);
            if (truncation != null && !truncation.SnapshotNumber.HasValue)
            {
                truncation.SnapshotNumber = snapshotNumber;
            }

            var snapshot = new Response.Snapshot(
                snapshotNumber,
                request,
                state.Width,
                state.Height,
                state.TextWidth,
                state.TextHeight,
                state.Dock,
                presses.GetValues(),
                presses.Offset,
                pressedKey == null ? Array.Empty<string>() : new[] { pressedKey },
                failures.GetValues(),
                failures.Offset,
                truncation != null,
                state.Memory
            );
            lastState = state;
            lastPressedKey = pressedKey;
            return snapshot;
        }
    }

    internal sealed class Record<T>
    {
        public uint? SnapshotNumber;
        public T Value;
    }

    internal sealed class RecordQueue<T>
    {
        private readonly Queue<Record<T>> records = new Queue<Record<T>>();

        public uint Offset { get; private set; }

        public void Push(T value, int limit)
        {
            if (records.Count < limit)
            {
                records.Enqueue(new Record<T> { Value = value });
            }
        }

        public void Acknowledge(uint snapshotNumber)
        {
            while (
                records.Count > 0
                && records.Peek().SnapshotNumber.HasValue
                && records.Peek().SnapshotNumber.Value <= snapshotNumber
            )
            {
                records.Dequeue();
                Offset = unchecked(Offset + 1);
            }
        }

        public void Clear()
        {
            Offset = unchecked(Offset + (uint)records.Count);
            records.Clear();
        }

        public bool HasUnsent()
        {
            foreach (Record<T> record in records)
            {
                if (!record.SnapshotNumber.HasValue)
                {
                    return true;
                }
            }
            return false;
        }

        public void Assign(uint snapshotNumber)
        {
            foreach (Record<T> record in records)
            {
                if (!record.SnapshotNumber.HasValue)
                {
                    record.SnapshotNumber = snapshotNumber;
                }
            }
        }

        public List<T> GetValues()
        {
            var values = new List<T>(records.Count);
            foreach (Record<T> record in records)
            {
                values.Add(record.Value);
            }
            return values;
        }
    }
}

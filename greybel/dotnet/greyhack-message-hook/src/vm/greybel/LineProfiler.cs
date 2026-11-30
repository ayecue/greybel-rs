using System;
using System.Collections.Generic;
using System.Linq;
using GreyHackMessageHook.Payloads;
using Miniscript;

namespace GreyHackMessageHook.Greybel
{
    /// <summary>
    /// Times each source line of a program: reads the clock only when the running line changes, and omits waits
    /// and the pauses between Grey Hack's execution slices.
    /// </summary>
    public sealed class LineProfiler
    {
        private sealed class LineState
        {
            public ulong Hits;
            public ulong Self;
        }

        private readonly Func<long> clock;
        private readonly Dictionary<(string Source, int LineNum), LineState> lines =
            new Dictionary<(string Source, int LineNum), LineState>();
        private SourceLoc location;
        private LineState current;
        private long lineStart;
        private bool isPaused;

        public LineProfiler(Func<long> clock)
        {
            this.clock = clock;
        }

        internal void Step(Stack<TAC.Context> contexts)
        {
            if (contexts.Count == 0)
            {
                return;
            }
            TAC.Context context = contexts.Peek();
            if (context.lineNum < 0 || context.lineNum >= context.code.Count)
            {
                return;
            }
            SourceLoc next = context.code[context.lineNum].location;
            if (
                next == null
                || ReferenceEquals(next, location)
                || (
                    location != null
                    && next.lineNum == location.lineNum
                    && next.context == location.context
                )
            )
            {
                return;
            }

            long now = clock();
            AddSelfTime(now);
            location = next;
            if (!lines.TryGetValue((next.context ?? "", next.lineNum), out current))
            {
                current = new LineState();
                lines.Add((next.context ?? "", next.lineNum), current);
            }
            current.Hits++;
            lineStart = now;
        }

        internal void Pause(long now)
        {
            if (isPaused)
            {
                return;
            }
            AddSelfTime(now);
            isPaused = true;
        }

        internal void Resume(long now)
        {
            isPaused = false;
            lineStart = now;
        }

        public IReadOnlyList<LineProfileEntry> GetProfile()
        {
            AddSelfTime(clock());
            return lines
                .OrderByDescending(pair => pair.Value.Self)
                .ThenBy(pair => pair.Key.Source, StringComparer.Ordinal)
                .ThenBy(pair => pair.Key.LineNum)
                .Select(pair => new LineProfileEntry(
                    pair.Key.Source,
                    pair.Key.LineNum,
                    pair.Value.Hits,
                    pair.Value.Self
                ))
                .ToArray();
        }

        private void AddSelfTime(long now)
        {
            if (current == null || isPaused)
            {
                return;
            }
            current.Self += (ulong)Math.Max(0, now - lineStart);
            lineStart = now;
        }
    }
}

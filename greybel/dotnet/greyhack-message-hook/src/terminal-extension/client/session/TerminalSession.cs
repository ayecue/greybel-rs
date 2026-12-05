using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading;
using BepInEx;
using UnityEngine;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The terminal extension of one terminal: shows its prints and executes their commands, responds to its request
    /// prompts and pushes snapshots into its program's input. Created on the network thread so prints and requests queue
    /// in order; everything queued runs on Unity's main thread. From the program's <c>Hello</c> until it ends or shows a
    /// prompt without a request, the session is registered: it captures the player's keys and pushes snapshots.
    /// </summary>
    public sealed class TerminalSession
    {
        private const float LayoutTimeout = 2f;
        private const string MissingRequestMessage = "the prompt's line has no request";

        private readonly int pid;
        private readonly DisplayGroup displays;
        private readonly SceneLayer layer = new SceneLayer();
        private readonly Queue<IEnumerator> queue = new Queue<IEnumerator>();
        private readonly TransactionBuffer transactions = new TransactionBuffer();
        private readonly SnapshotRecorder recorder = new SnapshotRecorder();
        private readonly SnapshotDebounce debounce = new SnapshotDebounce();
        private bool isQueueRunning;

        /// <summary>Grows with every <c>Hello</c>, so the pushes of an earlier registration end.</summary>
        private int registration;
        private volatile bool isRegistered;

        /// <summary>Request prompts that arrived and got no response yet.</summary>
        private int requestCount;

        /// <summary>Grows with every Ctrl+C, which drops the responses of the requests that arrived before it.</summary>
        private int cancelCount;

        /// <summary>
        /// The latest request line and its response: a program that got a snapshot instead of a request's response
        /// sends the request again, which gets this response without running twice.
        /// </summary>
        private string respondedLine;
        private string lastResponse;

        public TerminalSession(int pid, Func<List<ITerminalDisplay>> findDisplays)
        {
            this.pid = pid;
            displays = new DisplayGroup(findDisplays);
            Keyboard = new TerminalKeyboard(recorder);
        }

        /// <summary>The player's keys and the runtime's input keys, used on Unity's main thread.</summary>
        public TerminalKeyboard Keyboard { get; }

        /// <summary>The player's typing reaches the program through snapshots, not the terminal's line.</summary>
        public bool IsTypingBlocked()
        {
            return isRegistered || Volatile.Read(ref requestCount) > 0;
        }

        /// <summary>A request prompt arrived; called on the network thread, so no push starts after it.</summary>
        public void OpenRequest()
        {
            Interlocked.Increment(ref requestCount);
        }

        /// <summary>Called on the network thread for a prompt without a request: pushes end at once.</summary>
        public void StopSnapshots()
        {
            isRegistered = false;
        }

        /// <summary>Queues a print's text and commands; <paramref name="decodeMicroseconds"/> counts as extension time.</summary>
        public void QueueOutput(
            TerminalOutput output,
            bool replace,
            bool measure,
            long decodeMicroseconds,
            bool isTruncated
        )
        {
            Enqueue(Show(output, replace, measure, decodeMicroseconds, isTruncated));
        }

        /// <summary>Queues the response to a request line; a Ctrl+C before it runs drops the response.</summary>
        public void QueueRequest(string line)
        {
            Enqueue(Respond(line, cancelCount));
        }

        public void QueueEndRegistration()
        {
            Enqueue(CreateStep(EndRegistration));
        }

        /// <summary>Ctrl+C ends the program: the requests that arrived before get no response, which could reach bash.</summary>
        public void CancelRequests()
        {
            cancelCount++;
            EndRegistration();
        }

        public void ClearLines()
        {
            displays.Apply(display => display.ClearLines());
        }

        public void Dispose()
        {
            isRegistered = false;
            transactions.Clear();
            layer.Clear();
            displays.Release();
        }

        private void Enqueue(IEnumerator step)
        {
            queue.Enqueue(step);
            if (isQueueRunning)
            {
                return;
            }
            isQueueRunning = true;
            ThreadingHelper.Instance.StartCoroutine(DrainQueue());
        }

        private IEnumerator DrainQueue()
        {
            while (queue.Count > 0)
            {
                IEnumerator step = queue.Dequeue();
                // Stepping each step directly, not as a nested coroutine, runs a print that never waits within the
                // frame it arrives in.
                while (step.MoveNext())
                {
                    yield return step.Current;
                }
            }
            isQueueRunning = false;
        }

        private static IEnumerator CreateStep(Action action)
        {
            action();
            yield break;
        }

        private IEnumerator Show(
            TerminalOutput output,
            bool replace,
            bool measure,
            long decodeMicroseconds,
            bool isTruncated
        )
        {
            if (isTruncated)
            {
                recorder.RecordTruncation();
            }

            long extensionMicroseconds = decodeMicroseconds;
            if (replace && output.Segments[0].Command != null)
            {
                AddText("", true);
                replace = false;
            }
            foreach (TerminalSegment segment in output.Segments)
            {
                if (segment.Command == null)
                {
                    AddText(segment.Text, replace);
                    replace = false;
                    continue;
                }
                long commandStart = measure ? Stopwatch.GetTimestamp() : 0;
                RunCommand(segment.Command, segment.Index);
                if (measure)
                {
                    extensionMicroseconds +=
                        (Stopwatch.GetTimestamp() - commandStart) * 1000000L / Stopwatch.Frequency;
                }
            }
            if (measure)
            {
                ContextRegistry
                    .GetContextByPid(pid)
                    ?.Terminal.PublishExtensionTime(
                        extensionMicroseconds,
                        output.CommandCharacterCount,
                        output.ShowCount
                    );
            }
            yield break;
        }

        /// <summary>
        /// Runs a request line and sends its response as the prompt's input, in the frame it arrives unless a window
        /// animation runs.
        /// </summary>
        private IEnumerator Respond(string line, int requestCancelCount)
        {
            recorder.ShowPrompt();
            string response = line == respondedLine ? lastResponse : null;
            if (response == null)
            {
                Response result = null;
                List<CommandLine.Result> commands = CommandLine.ReadCommands(line);
                for (int index = 0; index < commands.Count; index++)
                {
                    Command command = commands[index].Command;
                    if (command == null)
                    {
                        result = new Response.Error(
                            CommandLine.DescribeFailure(index, null, commands[index].Error)
                        );
                        break;
                    }
                    switch (command)
                    {
                        case Command.Hello _:
                            if (!isRegistered)
                            {
                                registration++;
                                isRegistered = true;
                                ThreadingHelper.Instance.StartCoroutine(
                                    PushSnapshots(registration)
                                );
                            }
                            Canvas.ForceUpdateCanvases();
                            result = recorder.CreateSnapshot(
                                ReadState(),
                                TerminalClock.Milliseconds
                            );
                            break;
                        case Command.Size _:
                        case Command.TextSize _:
                            float deadline = Time.realtimeSinceStartup + LayoutTimeout;
                            while (
                                displays.IsMaximizationPending()
                                && Time.realtimeSinceStartup < deadline
                            )
                            {
                                yield return null;
                            }
                            Canvas.ForceUpdateCanvases();
                            result = CreateSize(command);
                            break;
                        default:
                            TransactionResult transaction = RunCommand(command, index);
                            if (command is Command.Commit && transaction != null)
                            {
                                result = new Response.Transaction(transaction);
                            }
                            break;
                    }
                }
                response = CommandLine.WriteResponse(
                    result ?? new Response.Error(MissingRequestMessage)
                );
            }
            if (cancelCount == requestCancelCount)
            {
                HiddenPromptTable.SendInput(pid, response);
            }
            respondedLine = line;
            lastResponse = response;
            recorder.FinishPrompt();
            Interlocked.Decrement(ref requestCount);
        }

        /// <summary>
        /// Each frame of a registration, writes the snapshot to the program's input when something changed, no prompt
        /// waits and <see cref="SnapshotDebounce"/> lets it go; after a window animation, so the snapshot has the
        /// window's final layout.
        /// </summary>
        private IEnumerator PushSnapshots(int pushRegistration)
        {
            while (isRegistered && registration == pushRegistration)
            {
                TerminalState state = ReadState();
                uint time = TerminalClock.Milliseconds;
                bool isPushAllowed =
                    !displays.IsMaximizationPending() && Volatile.Read(ref requestCount) == 0;
                if (
                    debounce.IsDue(
                        recorder.ChangeCount,
                        state,
                        isPushAllowed && recorder.HasPush(state),
                        time
                    )
                )
                {
                    Response.Snapshot snapshot = recorder.TakePush(state, time);
                    HiddenPromptTable.SendInput(pid, CommandLine.WriteResponse(snapshot));
                    debounce.Reset();
                }
                yield return null;
            }
        }

        private void EndRegistration()
        {
            isRegistered = false;
            Keyboard.ReleaseKeys();
            respondedLine = null;
            lastResponse = null;
        }

        /// <summary>
        /// Runs a printed or requested command through the open transaction; the result of a transaction that ended
        /// with it, or null.
        /// </summary>
        private TransactionResult RunCommand(Command command, int index)
        {
            TimeSpan now = TerminalClock.Now;
            TransactionResult timeoutResult = transactions.Expire(now);
            if (timeoutResult != null)
            {
                recorder.RecordTransaction(timeoutResult, TerminalClock.Milliseconds);
            }

            TransactionStep step = transactions.Receive(command, now, layer.GetMemory());
            switch (step.Kind)
            {
                case TransactionStepKind.Apply:
                    return Apply(step);
                case TransactionStepKind.Report:
                    recorder.RecordTransaction(step.Result, TerminalClock.Milliseconds);
                    return step.Result;
                case TransactionStepKind.Collect:
                    return null;
            }
            try
            {
                Execute(command);
            }
            catch (TerminalCommandException error)
            {
                RecordFailure(index, command, error);
            }
            return null;
        }

        /// <summary>Executes a complete transaction's commands without yielding, so they show in one frame.</summary>
        private TransactionResult Apply(TransactionStep step)
        {
            var failures = new List<Failure>();
            for (int index = 0; index < step.Commands.Count; index++)
            {
                Command command = step.Commands[index];
                try
                {
                    Execute(command);
                }
                catch (TerminalCommandException error)
                {
                    failures.Add(new Failure(CommandLine.GetIndex(command)));
                    RecordFailure(index, command, error);
                }
            }

            TransactionResult result = step.Result;
            var report = new TransactionResult(
                result.Transaction,
                result.Status,
                result.Received,
                failures
            );
            recorder.RecordTransaction(report, TerminalClock.Milliseconds);
            return report;
        }

        private void RecordFailure(int index, Command command, TerminalCommandException error)
        {
            recorder.RecordFailure(CommandLine.GetIndex(command), TerminalClock.Milliseconds);
            AddText(CommandLine.DescribeFailure(index, command, error), false);
        }

        private void Execute(Command command)
        {
            switch (command)
            {
                case Command.Hello _:
                case Command.Size _:
                case Command.TextSize _:
                    break;
                case Command.Resize resize:
                    displays.Apply(display =>
                        display.Resize(ToInt(resize.Width), ToInt(resize.Height))
                    );
                    break;
                case Command.Maximize _:
                    displays.Apply(display => display.SetMaximization(true));
                    break;
                case Command.Restore _:
                    displays.Apply(display => display.SetMaximization(false));
                    break;
                case Command.Move move:
                    displays.Apply(display => display.Move(move.X, move.Y));
                    break;
                case Command.Title title:
                    displays.Apply(display => display.SetTitle(title.Text));
                    break;
                case Command.RemoveLines remove:
                    displays.Apply(display => display.RemoveLines(ToInt(remove.Count)));
                    break;
                case Command.ReplaceLine replace:
                    displays.Apply(display =>
                        display.ReplaceLine(ToInt(replace.Index), replace.Text)
                    );
                    break;
                case Command.ScrollLock scroll:
                    displays.Apply(display => display.SetScrollLock(scroll.IsLocked));
                    break;
                default:
                    if (layer.Apply(command))
                    {
                        RegionFrame frame = layer.GetRegionFrame();
                        bool hasNewFrame = command is Command.Show;
                        displays.Apply(display => display.ShowRegion(frame, hasNewFrame));
                    }
                    break;
            }
        }

        private void AddText(string text, bool replace)
        {
            displays.Apply(display => display.AddText(text, replace));
        }

        private Response.Size CreateSize(Command command)
        {
            Vector2Int size;
            uint request;
            if (command is Command.Size sizeRequest)
            {
                size = displays.GetSize();
                request = sizeRequest.Request;
            }
            else
            {
                size = displays.GetTextSize();
                request = ((Command.TextSize)command).Request;
            }
            return new Response.Size(request, ToUint(size.x), ToUint(size.y));
        }

        private TerminalState ReadState()
        {
            Vector2Int size = displays.GetSize();
            Vector2Int textSize = displays.GetTextSize();
            return new TerminalState(
                ToUint(size.x),
                ToUint(size.y),
                ToUint(textSize.x),
                ToUint(textSize.y),
                layer.GetDock(),
                (uint)Math.Min(layer.GetMemory(), uint.MaxValue)
            );
        }

        private static int ToInt(uint value)
        {
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }

        private static uint ToUint(int value)
        {
            return value < 0 ? 0u : (uint)value;
        }
    }
}

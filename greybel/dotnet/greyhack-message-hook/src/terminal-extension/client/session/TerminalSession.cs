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
    /// <summary>Created on the network thread; queued work runs on Unity's main thread. Hello starts key capture and snapshots until program exit or a prompt without a request.</summary>
    public sealed class TerminalSession
    {
        private const float LayoutTimeoutSeconds = 2f;
        private const string NoRequestMessage = "the prompt's line has no request";

        private readonly int pid;
        private readonly DisplayGroup displays;
        private readonly SceneModel model = new SceneModel();
        private readonly Queue<IEnumerator> queue = new Queue<IEnumerator>();
        private readonly TransactionBuffer transactions = new TransactionBuffer();
        private readonly SnapshotRecorder recorder = new SnapshotRecorder();
        private readonly SnapshotDebounce debounce = new SnapshotDebounce();
        private bool isQueueActive;

        private int registration;
        private volatile bool isActive;

        private int requestCount;

        private int cancelCount;

        /// <summary>Caches the response because a snapshot can cause the program to retry its request.</summary>
        private string previousRequestLine;
        private string lastResponse;

        public TerminalSession(int pid, Func<List<ITerminalDisplay>> findDisplays)
        {
            this.pid = pid;
            displays = new DisplayGroup(findDisplays);
            Keyboard = new TerminalKeyboard(recorder);
        }

        /// <summary>Unity's main thread only.</summary>
        public TerminalKeyboard Keyboard { get; }

        public bool HasInputCapture()
        {
            return isActive || Volatile.Read(ref requestCount) > 0;
        }

        /// <summary>On the network thread; prevents subsequent pushes until the request completes.</summary>
        public void OpenRequest()
        {
            Interlocked.Increment(ref requestCount);
        }

        /// <summary>On the network thread.</summary>
        public void StopSnapshots()
        {
            isActive = false;
        }

        public void QueueOutput(
            TerminalOutput output,
            bool replace,
            bool measure,
            long decodeMicroseconds,
            bool hasTruncation
        )
        {
            Enqueue(Show(output, replace, measure, decodeMicroseconds, hasTruncation));
        }

        public void QueueRequest(string line)
        {
            Enqueue(Respond(line, cancelCount));
        }

        public void QueueEndRegistration()
        {
            Enqueue(CreateStep(EndRegistration));
        }

        public void QueueEndProgram()
        {
            Enqueue(CreateStep(EndProgram));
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
            isActive = false;
            transactions.Clear();
            model.Clear();
            displays.Release();
        }

        private void Enqueue(IEnumerator step)
        {
            queue.Enqueue(step);
            if (isQueueActive)
            {
                return;
            }
            isQueueActive = true;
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
            isQueueActive = false;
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
            bool hasTruncation
        )
        {
            if (hasTruncation)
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

        /// <summary>Responds in the arrival frame unless a window animation changes layout.</summary>
        private IEnumerator Respond(string line, int requestCancelCount)
        {
            recorder.ShowPrompt();
            string response = line == previousRequestLine ? lastResponse : null;
            if (response == null)
            {
                Response result = null;
                List<CommandBatch.Result> commands = CommandBatch.ReadCommands(line);
                for (int index = 0; index < commands.Count; index++)
                {
                    Command command = commands[index].Command;
                    if (command == null)
                    {
                        result = new Response.Error(
                            CommandBatch.DescribeFailure(index, null, commands[index].Error)
                        );
                        break;
                    }
                    switch (command)
                    {
                        case Command.Hello _:
                            if (!isActive)
                            {
                                registration++;
                                isActive = true;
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
                            float deadline = Time.realtimeSinceStartup + LayoutTimeoutSeconds;
                            while (
                                displays.IsMaximizeAnimating()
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
                response = CommandBatch.WriteResponse(
                    result ?? new Response.Error(NoRequestMessage)
                );
            }
            if (cancelCount == requestCancelCount)
            {
                HiddenPromptTable.SendInput(pid, response);
            }
            previousRequestLine = line;
            lastResponse = response;
            recorder.FinishPrompt();
            Interlocked.Decrement(ref requestCount);
            PushAfterResponse();
        }

        /// <summary>
        /// Grey Hack empties a program's pending input at its next <c>user_input</c>, so a debounced snapshot that
        /// arrives while the program runs between requests is lost unless <c>poll_input</c> reads it first. Written
        /// directly after a response, it arrives before the program continues.
        /// </summary>
        private void PushAfterResponse()
        {
            if (!isActive || Volatile.Read(ref requestCount) > 0 || displays.IsMaximizeAnimating())
            {
                return;
            }
            TerminalState state = ReadState();
            if (recorder.HasPush(state))
            {
                Push(state, TerminalClock.Milliseconds);
            }
        }

        /// <summary>Waits for window layout before sampling terminal size.</summary>
        private IEnumerator PushSnapshots(int pushRegistration)
        {
            while (isActive && registration == pushRegistration)
            {
                TerminalState state = ReadState();
                uint time = TerminalClock.Milliseconds;
                bool canPush =
                    !displays.IsMaximizeAnimating() && Volatile.Read(ref requestCount) == 0;
                if (
                    debounce.IsDue(
                        recorder.ChangeCount,
                        state,
                        canPush && recorder.HasPush(state),
                        time
                    )
                )
                {
                    Push(state, time);
                }
                yield return null;
            }
        }

        private void Push(TerminalState state, uint time)
        {
            Response.Snapshot snapshot = recorder.TakePush(state, time);
            HiddenPromptTable.SendInput(pid, CommandBatch.WriteResponse(snapshot));
            debounce.Reset();
        }

        private void EndRegistration()
        {
            isActive = false;
            Keyboard.ReleaseKeys();
            previousRequestLine = null;
            lastResponse = null;
        }

        private void EndProgram()
        {
            EndRegistration();
            transactions.Clear();
            model.Clear();
            RegionLayout regionLayout = model.GetRegionLayout();
            displays.Apply(display => display.ShowRegion(regionLayout, false));
        }

        private TransactionResult RunCommand(Command command, int index)
        {
            TimeSpan now = TerminalClock.Now;
            TransactionResult timeoutResult = transactions.Expire(now);
            if (timeoutResult != null)
            {
                recorder.RecordTransaction(timeoutResult, TerminalClock.Milliseconds);
            }

            TransactionStep step = transactions.Receive(command, now, model.GetMemory());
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

        /// <summary>No yields, so all commands render in one frame.</summary>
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
                    failures.Add(new Failure(CommandBatch.GetIndex(command)));
                    RecordFailure(index, command, error);
                }
            }

            TransactionResult result = step.Result;
            var report = new TransactionResult(
                result.Transaction,
                result.Status,
                result.ArrivalCount,
                failures
            );
            recorder.RecordTransaction(report, TerminalClock.Milliseconds);
            return report;
        }

        private void RecordFailure(int index, Command command, TerminalCommandException error)
        {
            recorder.RecordFailure(CommandBatch.GetIndex(command), TerminalClock.Milliseconds);
            AddText(CommandBatch.DescribeFailure(index, command, error), false);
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
                    if (model.Apply(command))
                    {
                        RegionLayout regionLayout = model.GetRegionLayout();
                        bool hasNewFrame = command is Command.Show;
                        displays.Apply(display => display.ShowRegion(regionLayout, hasNewFrame));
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
                model.GetDock(),
                (uint)Math.Min(model.GetMemory(), uint.MaxValue)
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

using System;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using BepInEx;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    /// <summary>
    /// Detects a frozen game: every poll it queues a probe on the game's main thread, and reports a stall once no
    /// probe has run for <see cref="Limit"/>. Build steps run on the main thread, so a stalled main thread stalls them.
    /// </summary>
    public sealed class FrameWatchdog
    {
        public static readonly FrameWatchdog Game = new FrameWatchdog(
            action => ThreadingHelper.Instance.StartSyncInvoke(action),
            () => Stopwatch.GetTimestamp() * TimeSpan.TicksPerSecond / Stopwatch.Frequency,
            TimeSpan.FromSeconds(30),
            TimeSpan.FromSeconds(1)
        );

        private readonly Action<Action> invokeOnMainThread;
        private readonly Func<long> ticks;
        private readonly TimeSpan pollInterval;
        private long lastProbe;

        public FrameWatchdog(
            Action<Action> invokeOnMainThread,
            Func<long> ticks,
            TimeSpan limit,
            TimeSpan pollInterval
        )
        {
            this.invokeOnMainThread = invokeOnMainThread;
            this.ticks = ticks;
            this.pollInterval = pollInterval;
            Limit = limit;
            lastProbe = ticks();
        }

        public TimeSpan Limit { get; }

        public string StallMessage =>
            $"Grey Hack stopped responding: its main thread ran nothing for {Limit.TotalSeconds:0} seconds";

        /// <summary>Completes once the main thread runs no probe for <see cref="Limit"/>, or when cancelled.</summary>
        public async Task WaitForStall(CancellationToken cancellation)
        {
            Interlocked.Exchange(ref lastProbe, ticks());

            while (!cancellation.IsCancellationRequested)
            {
                invokeOnMainThread(() => Interlocked.Exchange(ref lastProbe, ticks()));

                try
                {
                    await Task.Delay(pollInterval, cancellation);
                }
                catch (TaskCanceledException)
                {
                    return;
                }

                if (ticks() - Interlocked.Read(ref lastProbe) > Limit.Ticks)
                {
                    return;
                }
            }
        }

        /// <summary>
        /// Awaits <paramref name="step"/>; returns false when the main thread stalls first, true when the step ends.
        /// </summary>
        public async Task<bool> Run(Task step)
        {
            using (var cancellation = new CancellationTokenSource())
            {
                Task stall = WaitForStall(cancellation.Token);
                Task first = await Task.WhenAny(step, stall);

                cancellation.Cancel();

                if (first == step)
                {
                    await step;

                    return true;
                }

                return false;
            }
        }
    }
}

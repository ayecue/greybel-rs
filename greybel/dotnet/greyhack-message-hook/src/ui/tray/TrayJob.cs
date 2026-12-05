using System.Collections.Generic;

namespace GreyHackMessageHook
{
    public enum TrayJobKind
    {
        Run,
        Deploy,
    }

    /// <summary>An ongoing job of the tray panel: what a click on it opens, its name and its state.</summary>
    public sealed class TrayJob
    {
        public TrayJob(TrayJobKind kind, string id, string name, string state, float fraction)
        {
            Kind = kind;
            Id = id;
            Name = name;
            State = state;
            Fraction = fraction;
        }

        public TrayJobKind Kind { get; }

        /// <summary>The context id of a run or the session id of a deploy.</summary>
        public string Id { get; }

        public string Name { get; }

        public string State { get; }

        /// <summary>A deploy's progress from 0 to 1; -1 for a run, which has no bar.</summary>
        public float Fraction { get; }

        public string GetLine()
        {
            return Name + HookStyle.Separator + State;
        }

        /// <summary>The runs, then the deploys in their order.</summary>
        public static List<TrayJob> Create(
            IReadOnlyList<RunSummary> runs,
            IReadOnlyList<DeploySummary> deploys
        )
        {
            var jobs = new List<TrayJob>();
            foreach (RunSummary run in runs)
            {
                jobs.Add(
                    new TrayJob(TrayJobKind.Run, run.ContextId, run.ProgramName, run.StateLine, -1f)
                );
            }
            foreach (DeploySummary deploy in deploys)
            {
                jobs.Add(
                    new TrayJob(
                        TrayJobKind.Deploy,
                        deploy.SessionId,
                        deploy.Title,
                        deploy.ProgressText,
                        deploy.Fraction
                    )
                );
            }
            return jobs;
        }
    }
}

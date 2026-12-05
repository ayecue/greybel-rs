#nullable enable
using System.Collections.Generic;
using System.Globalization;
using GreyHackMessageHook.Deploy;

namespace GreyHackMessageHook
{
    /// <summary>The deploy script's steps from its progress lines, in the order it runs them.</summary>
    public sealed class InstallerProgress
    {
        private readonly InstallerStep check = new InstallerStep("Check assets");
        private readonly InstallerStep deletion = new InstallerStep("Delete removed");
        private readonly InstallerStep write = new InstallerStep("Write files");
        private readonly InstallerStep compilation = new InstallerStep("Compile");
        private readonly InstallerStep finish = new InstallerStep("Finish");
        private readonly InstallerStep[] steps;
        private string? failure;
        private bool isComplete;

        public InstallerProgress()
        {
            steps = new[] { check, deletion, write, compilation, finish };
        }

        public IReadOnlyList<InstallerStep> GetSteps()
        {
            return steps;
        }

        public void Apply(Progress step)
        {
            switch (step)
            {
                case Progress.Comparison comparison:
                    Compare((int)comparison.CompareCount, (int)comparison.AssetCount);
                    break;
                case Progress.Deletion:
                    Delete();
                    break;
                case Progress.Check result:
                    EndCheck((int)result.MatchCount, (int)result.ChangeCount);
                    break;
                case Progress.Plan plan:
                    Plan((int)plan.WriteCount, (int)plan.CompileCount);
                    break;
                case Progress.Write:
                    Write();
                    break;
                case Progress.CompilationStart start:
                    StartCompilation(start.Entry);
                    break;
                case Progress.CompilationEnd:
                    EndCompilation();
                    break;
                case Progress.Failure error:
                    Fail(error.Command, error.Reason);
                    break;
                case Progress.Completion:
                    foreach (InstallerStep open in steps)
                    {
                        if (open != finish && open.State == InstallerStepState.Active)
                        {
                            open.Set(InstallerStepState.Complete, open.Text);
                        }
                    }
                    finish.Set(InstallerStepState.Active, "Finishing");
                    break;
            }
        }

        /// <summary>An empty <paramref name="errorMessage"/> ends the deploy without failure.</summary>
        public void End(string errorMessage)
        {
            isComplete = true;
            if (errorMessage.Length > 0 && failure == null)
            {
                failure = errorMessage;
            }
            foreach (InstallerStep open in steps)
            {
                if (open == finish || !open.IsOpen())
                {
                    continue;
                }
                if (failure == null)
                {
                    open.Set(InstallerStepState.Complete, open.Text);
                }
                else
                {
                    open.Set(InstallerStepState.Stop, "Stopped");
                }
            }
            if (failure == null)
            {
                finish.Set(InstallerStepState.Complete, "Done");
            }
            else
            {
                finish.Set(InstallerStepState.Failure, failure);
            }
        }

        public bool IsComplete()
        {
            return isComplete;
        }

        public bool HasFailure()
        {
            return failure != null;
        }

        /// <summary>The deploy's state in a few words: the current step's, or the end's.</summary>
        public string Describe()
        {
            if (finish.State != InstallerStepState.Idle)
            {
                return finish.Text;
            }
            foreach (InstallerStep step in steps)
            {
                if (step.State == InstallerStepState.Active)
                {
                    return step.Text;
                }
            }
            return "Starting";
        }

        /// <summary>From 0 to 1 over the entire deploy.</summary>
        public float GetFraction()
        {
            if (isComplete && failure == null)
            {
                return 1f;
            }
            int finishCount = (check.IsOpen() ? 0 : 1) + write.Count + compilation.Count;
            int total = 2 + System.Math.Max(write.Total, 0) + System.Math.Max(compilation.Total, 0);
            return System.Math.Min(1f, (float)finishCount / total);
        }

        private void Compare(int count, int total)
        {
            check.SetCount(count, total);
            check.Set(
                InstallerStepState.Active,
                Count(count) + " of " + Count(total) + " compared"
            );
            if (deletion.State == InstallerStepState.Idle)
            {
                deletion.Set(InstallerStepState.Active, "Looking for removed assets");
            }
        }

        private void Delete()
        {
            deletion.SetCount(deletion.Count + 1, -1);
            deletion.Set(InstallerStepState.Active, Count(deletion.Count) + " deleted");
        }

        private void EndCheck(int matchCount, int changeCount)
        {
            int total = matchCount + changeCount;
            check.SetCount(total, total);
            check.Set(
                InstallerStepState.Complete,
                Count(matchCount)
                    + " unchanged"
                    + HookStyle.Separator
                    + Count(changeCount)
                    + " to write"
            );
            if (deletion.Count > 0)
            {
                deletion.Set(InstallerStepState.Complete, Count(deletion.Count) + " deleted");
            }
            else
            {
                deletion.Set(InstallerStepState.Skip, "None");
            }
        }

        private void Plan(int writeCount, int compileCount)
        {
            if (check.State == InstallerStepState.Idle)
            {
                check.Set(InstallerStepState.Skip, "No assets");
                deletion.Set(InstallerStepState.Skip, "No assets");
            }
            write.SetCount(write.Count, writeCount);
            if (writeCount == 0)
            {
                write.Set(InstallerStepState.Skip, "Nothing to write");
            }
            else
            {
                write.Set(InstallerStepState.Active, DescribeWrites());
            }
            compilation.SetCount(compilation.Count, compileCount);
            if (compileCount == 0)
            {
                compilation.Set(InstallerStepState.Skip, "Nothing to compile");
            }
        }

        private void Write()
        {
            write.SetCount(write.Count + 1, write.Total);
            write.Set(
                write.Total >= 0 && write.Count >= write.Total
                    ? InstallerStepState.Complete
                    : InstallerStepState.Active,
                DescribeWrites()
            );
        }

        private string DescribeWrites()
        {
            return write.Total < 0 || write.Count >= write.Total
                ? Count(write.Count) + " written"
                : Count(write.Count) + " of " + Count(write.Total) + " written";
        }

        private void StartCompilation(string entry)
        {
            if (write.IsOpen())
            {
                write.Set(InstallerStepState.Complete, DescribeWrites());
            }
            string name = entry.Substring(entry.LastIndexOf('/') + 1);
            compilation.Set(
                InstallerStepState.Active,
                compilation.Total < 0
                    ? name
                    : name
                        + HookStyle.Separator
                        + Count(compilation.Count)
                        + " of "
                        + Count(compilation.Total)
            );
        }

        private void EndCompilation()
        {
            compilation.SetCount(compilation.Count + 1, compilation.Total);
            bool isDone = compilation.Total >= 0 && compilation.Count >= compilation.Total;
            compilation.Set(
                isDone ? InstallerStepState.Complete : InstallerStepState.Active,
                isDone || compilation.Total < 0
                    ? Count(compilation.Count) + " compiled"
                    : Count(compilation.Count) + " of " + Count(compilation.Total) + " compiled"
            );
        }

        private void Fail(string command, string reason)
        {
            failure = command + " failed: " + reason;
            InstallerStep step = command switch
            {
                "check" => check,
                "write" => write,
                "compile" => compilation,
                _ => finish,
            };
            step.Set(InstallerStepState.Failure, reason);
        }

        private static string Count(int count)
        {
            return count.ToString(CultureInfo.InvariantCulture);
        }
    }
}

#nullable enable
using System.Globalization;
using GreyHackMessageHook.Deploy;

namespace GreyHackMessageHook
{
    public sealed class InstallerProgress
    {
        /// <summary>-1 until <c>Plan</c>.</summary>
        private int writeTotal = -1;
        private int writeCount;
        private string status = "Starting the deploy script";
        private string? failure;
        private Progress.Completion? summary;
        private bool isComplete;

        public void Apply(Progress step)
        {
            switch (step)
            {
                case Progress.Plan plan:
                    writeTotal = (int)plan.WriteCount;
                    status =
                        "Writing "
                        + plan.WriteCount.ToString(CultureInfo.InvariantCulture)
                        + " files";
                    break;
                case Progress.Check check:
                    status =
                        "Checked the assets: "
                        + check.MatchCount.ToString(CultureInfo.InvariantCulture)
                        + " unchanged, "
                        + check.ChangeCount.ToString(CultureInfo.InvariantCulture)
                        + " to write";
                    break;
                case Progress.Deletion deletion:
                    status = "Deleted " + deletion.Path;
                    break;
                case Progress.Write write:
                    writeCount++;
                    status = "Written " + write.Path;
                    break;
                case Progress.CompilationStart compilation:
                    status = "Compiling " + compilation.Entry;
                    break;
                case Progress.CompilationEnd program:
                    status = "Compiled " + program.Binary;
                    break;
                case Progress.Failure error:
                    failure = error.Command + " failed: " + error.Reason;
                    status = failure;
                    break;
                case Progress.Completion counts:
                    summary = counts;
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
            status = failure ?? "Done";
        }

        public bool IsComplete()
        {
            return isComplete;
        }

        public bool HasFailure()
        {
            return failure != null;
        }

        /// <summary>From 0 to 1; 0 until the count of writes is known.</summary>
        public float GetFraction()
        {
            if (isComplete && failure == null)
            {
                return 1f;
            }
            return writeTotal <= 0 ? 0f : System.Math.Min(1f, (float)writeCount / writeTotal);
        }

        public string GetCountText()
        {
            string count = writeCount.ToString(CultureInfo.InvariantCulture);
            return writeTotal < 0
                ? count + " written"
                : count + " of " + writeTotal.ToString(CultureInfo.InvariantCulture) + " written";
        }

        public string GetStatusText()
        {
            return status;
        }

        public string GetSummaryText()
        {
            if (summary == null)
            {
                return "";
            }
            return "Written "
                + summary.WriteCount.ToString(CultureInfo.InvariantCulture)
                + HookStyle.Separator
                + "Unchanged "
                + summary.MatchCount.ToString(CultureInfo.InvariantCulture)
                + HookStyle.Separator
                + "Deleted "
                + summary.DeleteCount.ToString(CultureInfo.InvariantCulture)
                + HookStyle.Separator
                + "Compiled "
                + summary.CompileCount.ToString(CultureInfo.InvariantCulture);
        }
    }
}

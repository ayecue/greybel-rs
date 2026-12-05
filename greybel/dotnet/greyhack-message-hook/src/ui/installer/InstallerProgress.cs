#nullable enable
using System.Globalization;
using GreyHackMessageHook.Deploy;

namespace GreyHackMessageHook
{
    /// <summary>The state of a deploy that the installer window shows, from the deploy script's progress lines.</summary>
    public sealed class InstallerProgress
    {
        /// <summary>-1 until <c>Planned</c>.</summary>
        private int writeTotal = -1;
        private int writeCount;
        private string status = "Starting the deploy script";
        private string? failure;
        private Progress.Finished? summary;
        private bool hasEnded;

        public void Apply(Progress step)
        {
            switch (step)
            {
                case Progress.Planned plan:
                    writeTotal = (int)plan.Writes;
                    status =
                        "Writing " + plan.Writes.ToString(CultureInfo.InvariantCulture) + " files";
                    break;
                case Progress.Checked check:
                    status =
                        "Checked the assets: "
                        + check.Unchanged.ToString(CultureInfo.InvariantCulture)
                        + " unchanged, "
                        + check.Changed.ToString(CultureInfo.InvariantCulture)
                        + " to write";
                    break;
                case Progress.Deleted deletion:
                    status = "Deleted " + deletion.Path;
                    break;
                case Progress.Written write:
                    writeCount++;
                    status = "Written " + write.Path;
                    break;
                case Progress.Compiling compilation:
                    status = "Compiling " + compilation.Entry;
                    break;
                case Progress.Compiled program:
                    status = "Compiled " + program.Binary;
                    break;
                case Progress.Failed error:
                    failure = error.Command + " failed: " + error.Reason;
                    status = failure;
                    break;
                case Progress.Finished counts:
                    summary = counts;
                    break;
            }
        }

        /// <summary>An empty <paramref name="errorMessage"/> ends the deploy without failure.</summary>
        public void End(string errorMessage)
        {
            hasEnded = true;
            if (errorMessage.Length > 0 && failure == null)
            {
                failure = errorMessage;
            }
            status = failure ?? "Done";
        }

        public bool HasEnded()
        {
            return hasEnded;
        }

        public bool HasFailure()
        {
            return failure != null;
        }

        /// <summary>From 0 to 1; 0 until the count of writes is known.</summary>
        public float GetFraction()
        {
            if (hasEnded && failure == null)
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

        /// <summary>The counts of the script's summary; empty before it.</summary>
        public string GetSummaryText()
        {
            if (summary == null)
            {
                return "";
            }
            return "Written "
                + summary.Written.ToString(CultureInfo.InvariantCulture)
                + HookStyle.Separator
                + "Unchanged "
                + summary.Unchanged.ToString(CultureInfo.InvariantCulture)
                + HookStyle.Separator
                + "Deleted "
                + summary.Deleted.ToString(CultureInfo.InvariantCulture)
                + HookStyle.Separator
                + "Compiled "
                + summary.Compiled.ToString(CultureInfo.InvariantCulture);
        }
    }
}

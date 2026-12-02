using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// A received print unzipped and split once on the network reader thread, shared by the terminal extension and
    /// the hook's program contexts, which handle the same message one after another.
    /// </summary>
    public sealed class ReceivedPrint
    {
        [System.ThreadStatic]
        private static ReceivedPrint last;

        private readonly PrintSentClientRpc message;
        private TerminalOutput output;

        public readonly string Text;

        private ReceivedPrint(PrintSentClientRpc message)
        {
            this.message = message;
            Text =
                message.ZipOutput == null || message.ZipOutput.Length == 0
                    ? ""
                    : StringCompressor.Unzip(message.ZipOutput);
        }

        public static ReceivedPrint Read(PrintSentClientRpc message)
        {
            if (last == null || !ReferenceEquals(last.message, message))
            {
                last = new ReceivedPrint(message);
            }
            return last;
        }

        public TerminalOutput GetOutput()
        {
            return output ??= TerminalOutput.Split(Text);
        }
    }
}

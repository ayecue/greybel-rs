#nullable enable
namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>A command that can't be parsed or executed; the message matches the Rust crate's.</summary>
    public sealed class TerminalCommandException : System.Exception
    {
        public TerminalCommandException(string message, string? command = null)
            : base(message)
        {
            Command = command;
        }

        /// <summary>The name of the command a decoding failure belongs to.</summary>
        public string? Command { get; }
    }
}

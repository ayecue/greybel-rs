using System.Diagnostics;

namespace GreyHackMessageHook
{
    /// <summary>Unity log output of Debug builds; release builds remove the calls and their arguments.</summary>
    static class Logger
    {
        private const int MessageLimit = 512;
        private const int MessageStart = 200;

        [Conditional("DEBUG")]
        public static void Log(object message)
        {
            UnityEngine.Debug.Log(message);
        }

        [Conditional("DEBUG")]
        public static void LogError(object message)
        {
            UnityEngine.Debug.LogError(message);
        }

        /// <summary>Logs a network message, shortened when it's long such as a terminal frame.</summary>
        [Conditional("DEBUG")]
        public static void LogMessage(string prefix, string message)
        {
            UnityEngine.Debug.Log(
                message.Length <= MessageLimit
                    ? prefix + message
                    : prefix
                        + message.Substring(0, MessageStart)
                        + "... ("
                        + message.Length
                        + " characters)"
            );
        }
    }
}

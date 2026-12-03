#nullable enable

using System;

namespace GreyHackMessageHook
{
    public static class FeatureList
    {
        public const string TerminalExtension = "terminal-extension";

        public static bool Contains(string? value, string feature)
        {
            if (value == null)
            {
                return true;
            }
            foreach (string item in value.Split(','))
            {
                if (string.Equals(item.Trim(), feature, StringComparison.Ordinal))
                {
                    return true;
                }
            }
            return false;
        }
    }
}

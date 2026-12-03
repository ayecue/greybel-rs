using System.Collections.Generic;
using BepInEx;
using GreyHackMessageHook.Game;
using HarmonyLib;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    [HarmonyPatch]
    public static class TerminalExtensionPatch
    {
        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "UpdatePollInput")]
        private static bool UpdatePollInput(Terminal __instance, string newPollInput)
        {
            return !TerminalExtensionHost.CaptureKey(__instance.GetPID(), newPollInput);
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "ResetPollInput")]
        private static bool ResetPollInput(Terminal __instance)
        {
            return !TerminalExtensionHost.CaptureKey(__instance.GetPID(), "");
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(GreyScriptHelperServer), "InputUserServerRpc")]
        private static bool InputUserServerRpc(byte[] zipLinea, int terminalPID)
        {
            if (!TerminalExtensionHost.IsKeyCaptureActive(terminalPID))
            {
                return true;
            }

            string text = StringCompressor.Unzip(zipLinea);
            if (CommandLine.IsLine(text))
            {
                return true;
            }

            TerminalExtensionHost.EnqueueKeyCapture(terminalPID, text);
            return false;
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(PlayerClientMethods), "CloseProgramClientRpc")]
        private static void CloseProgram(int PID, bool isScript)
        {
            if (!isScript || ContextRegistry.GetContextByPid(PID) == null)
            {
                TerminalExtensionHost.Remove(PID);
            }
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(PlayerClientMethods), "CloseConnectionClientRpc")]
        private static void CloseConnection(int terminalPID)
        {
            TerminalExtensionHost.Remove(terminalPID);
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(PlayerClientMethods), "CloseWindowsClientRpc")]
        private static void CloseWindows(List<int> PIDs)
        {
            foreach (int pid in PIDs)
            {
                TerminalExtensionHost.Remove(pid);
            }
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "CloseTaskBar")]
        private static void CloseTerminal(Terminal __instance)
        {
            TerminalExtensionHost.Remove(__instance.GetPID());
        }
    }
}

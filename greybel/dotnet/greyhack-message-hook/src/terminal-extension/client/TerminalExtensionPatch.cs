using System.Collections.Generic;
using HarmonyLib;

namespace GreyHackMessageHook.TerminalExtension
{
    [HarmonyPatch]
    public static class TerminalExtensionPatch
    {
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

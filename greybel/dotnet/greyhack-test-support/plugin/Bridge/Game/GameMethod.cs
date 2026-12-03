using System.Reflection;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal static class GameMethod
{
    public static readonly MethodInfo NetworkGetNextIp = typeof(NetworkLan).GetMethod(
        "GetNextIP",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo NetworkAllowMainServicesFw = typeof(NetworkLan).GetMethod(
        "AllowMainServicesFw",
        BindingFlags.Instance | BindingFlags.NonPublic,
        null,
        System.Type.EmptyTypes,
        null
    );

    public static readonly MethodInfo NetworkUpdateNpcsLocalIps = typeof(NetworkLan).GetMethod(
        "UpdateNpcsLocalIps",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo VersionsGeneraExploit = typeof(VersionsControl).GetMethod(
        "GeneraExploit",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    /// <summary>The game calls this when replying to the update-libraries mail.</summary>
    public static readonly MethodInfo PersonaUpdateReportedNetworks = typeof(Persona).GetMethod(
        "UpdateReportedNetworks",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo VersionsMarkVisibleVulnerabilities =
        typeof(VersionsControl).GetMethod(
            "MarkVisibleVulnerabilitiesAsUsed",
            BindingFlags.Instance | BindingFlags.NonPublic
        );

    public static readonly MethodInfo VersionsCheckUpdatePrograms =
        typeof(VersionsControl).GetMethod(
            "CheckUpdatePrograms",
            BindingFlags.Instance | BindingFlags.NonPublic
        );

    /// <summary>A key press in a terminal whose program polls input (<c>Terminal.OnGUI</c>).</summary>
    public static readonly MethodInfo TerminalUpdatePollInput = typeof(Terminal).GetMethod(
        "UpdatePollInput",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    /// <summary>The terminal's handler of IMGUI events, such as key-downs and key-ups.</summary>
    public static readonly MethodInfo TerminalOnGui = typeof(Terminal).GetMethod(
        "OnGUI",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    /// <summary>The key's release (<c>Terminal.OnGUI</c>).</summary>
    public static readonly MethodInfo TerminalResetPollInput = typeof(Terminal).GetMethod(
        "ResetPollInput",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo AppLauncherProgram = typeof(AppLauncher).GetField(
        "program",
        BindingFlags.Instance | BindingFlags.NonPublic
    );
}

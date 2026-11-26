using GreyHackTestSupport.Platform;
using Typecast.Json.Read;

namespace GreyHackTestSupport.Setup;

/// <summary>
/// Sets up the game copy with greyhack-setup, the command line of <c>apps/rs/greyhack-setup-wizard</c> built without
/// its window: it finds the installed game, installs BepInEx and the message hook, and sets the hook's port.
/// </summary>
internal static class SetupTool
{
    /// <summary>The installed game: <c>GREY_HACK_PATH</c>, else the one in the Steam libraries.</summary>
    public static GameLayout Locate() => ReadGame(Run(["status"]));

    public static GameLayout Read(string folder) => ReadGame(Run(["status", "--game", folder]));

    /// <summary>
    /// Installs greyhack-setup's BepInEx release of <paramref name="major"/> unless the game has it, downloading into
    /// <paramref name="downloads"/>.
    /// </summary>
    public static void EnsureBepInEx(GameLayout game, BepInExMajor major, string downloads)
    {
        StatusReport report = Run(["status", "--game", game.Folder]);
        BepInExReleaseLink release = report.BepinexReleases.Single(release => release.Major == major);
        if (report.Status.Bepinex is { } installation
            && installation.Major == major
            && installation.Version == release.Version)
        {
            return;
        }
        Run([
            "bepinex",
            "install",
            "--bepinex",
            ((int)major).ToString(),
            "--game",
            game.Folder,
            "--cache",
            downloads,
            "--yes",
        ]);
    }

    /// <summary>Installs the message hook <paramref name="assembly"/>, the build for <paramref name="major"/>.</summary>
    public static void InstallHook(GameLayout game, BepInExMajor major, string assembly) =>
        Run([
            "hook",
            "install",
            "--assembly",
            assembly,
            "--bepinex",
            ((int)major).ToString(),
            "--game",
            game.Folder,
        ]);

    public static void SetPort(GameLayout game, int port) =>
        Run(["configure", "--port", port.ToString(), "--game", game.Folder]);

    /// <summary>
    /// Runs greyhack-setup with <c>--json</c>; returns the report of its last status or done line, or throws its error.
    /// </summary>
    private static StatusReport Run(IEnumerable<string> arguments)
    {
        ExternalProcess run = ExternalProcess.Run(
            "cargo",
            [
                "run",
                "--quiet",
                "--manifest-path",
                Repository.AppsManifest,
                "--package",
                "greyhack-setup-wizard",
                "--no-default-features",
                "--",
                .. arguments,
                "--json",
            ]
        );
        StatusReport? last = null;
        foreach (string line in run.Output.Split('\n'))
        {
            if (!line.StartsWith('{'))
            {
                continue;
            }
            switch (JsonReader.Parse(line).ReadDocument(SetupEvent.ReadJson))
            {
                case SetupEvent.Error error:
                    throw new TestSupportException($"greyhack-setup: {error.Message}");
                case SetupEvent.Status status:
                    last = status.Value;
                    break;
                case SetupEvent.Done done:
                    last = done.Value;
                    break;
            }
        }
        return run.Succeeded && last is { } report
            ? report
            : throw new TestSupportException($"greyhack-setup failed:\n{run.Output}");
    }

    private static GameLayout ReadGame(StatusReport report) =>
        new(report.Status.Folder, report.Status.Executable);
}

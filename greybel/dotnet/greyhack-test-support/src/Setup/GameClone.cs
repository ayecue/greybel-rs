using GreyHackTestSupport.Platform;

namespace GreyHackTestSupport.Setup;

/// <summary>
/// Work-folder copy of the installed game using APFS cloning on macOS or reflinks elsewhere to share disk blocks.
/// Plugins, configuration, and the single-player world remain independent.
/// </summary>
internal static class GameClone
{
    /// <summary>Game assembly paths inside a game folder: the macOS app bundle's, then Windows' and Linux'.</summary>
    private static readonly string[] AssemblyPaths =
    [
        Path.Combine(
            "Grey Hack.app",
            "Contents",
            "Resources",
            "Data",
            "Managed",
            "Assembly-CSharp.dll"
        ),
        Path.Combine("Grey Hack_Data", "Managed", "Assembly-CSharp.dll"),
    ];

    /// <summary>
    /// Creates <paramref name="clone"/> from <paramref name="source"/> if the clone does not exist, and creates it
    /// again when its game assembly differs from the source's, after a game update.
    /// </summary>
    public static void Ensure(string source, string clone)
    {
        if (Directory.Exists(clone))
        {
            if (IsCurrent(source, clone))
            {
                return;
            }
            Directory.Delete(clone, recursive: true);
        }
        string[] options = OperatingSystem.IsMacOS() ? ["-cR"] : ["-a", "--reflink=auto"];
        ExternalProcess copy = ExternalProcess.Run("cp", [.. options, source, clone]);
        if (!copy.Succeeded)
        {
            throw new TestSupportException($"cloning {source} into {clone} failed: {copy.Output}");
        }
    }

    /// <summary>Whether <paramref name="clone"/> has the same game assembly as <paramref name="source"/>.</summary>
    public static bool IsCurrent(string source, string clone)
    {
        foreach (string path in AssemblyPaths)
        {
            string original = Path.Combine(source, path);
            if (File.Exists(original))
            {
                string copy = Path.Combine(clone, path);
                return File.Exists(copy)
                    && File.ReadAllBytes(original).AsSpan().SequenceEqual(File.ReadAllBytes(copy));
            }
        }
        return true;
    }
}

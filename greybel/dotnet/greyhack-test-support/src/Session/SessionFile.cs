using System.Diagnostics;
using GreyHackTestSupport.Game;
using GreyHackTestSupport.Platform;

namespace GreyHackTestSupport.Session;

internal sealed class SessionFile(WorkFolder folder)
{
    public void Write(SessionRecord record) =>
        File.WriteAllText(folder.SessionFile, record.ToJson());

    public SessionRecord? ReadLive()
    {
        SessionRecord? record = Read();
        if (record is null || !IsProcessActive(record.Pid))
        {
            return null;
        }
        return LocalPort.Listens(record.Port) && LocalPort.Listens(record.TestPort) ? record : null;
    }

    public SessionRecord? Read() =>
        File.Exists(folder.SessionFile)
            ? SessionRecord.Parse(File.ReadAllText(folder.SessionFile))
            : null;

    public void UpdateLastUse() => File.SetLastWriteTimeUtc(folder.SessionFile, DateTime.UtcNow);

    public bool IsIdle(TimeSpan idleTimeout) =>
        DateTime.UtcNow - File.GetLastWriteTimeUtc(folder.SessionFile) > idleTimeout;

    public void RequestStop() => File.WriteAllText(folder.StopFile, "");

    public void WriteExit(SessionExit exit) => File.WriteAllText(folder.ExitFile, exit.ToJson());

    public SessionExit? ReadExit() =>
        File.Exists(folder.ExitFile) ? SessionExit.Parse(File.ReadAllText(folder.ExitFile)) : null;

    public bool HasStopRequest => File.Exists(folder.StopFile);

    public void Clear()
    {
        File.Delete(folder.SessionFile);
        File.Delete(folder.StopFile);
    }

    public static bool IsProcessActive(int pid)
    {
        try
        {
            using Process host = Process.GetProcessById(pid);
            return !host.HasExited;
        }
        catch (ArgumentException)
        {
            return false;
        }
    }
}

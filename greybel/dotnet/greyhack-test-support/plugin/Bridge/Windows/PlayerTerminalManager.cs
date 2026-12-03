using System;
using System.Globalization;
using System.Threading.Tasks;
using GreyHackMessageHook;
using GreyHackMessageHook.TerminalExtension;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol;
using NetworkMessages;
using TerminalPoolSystem;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.UI;
using GameProtocol = GreyHackMessageHook.Protocol;

namespace GreyHackTestSupport.Plugin.Bridge.Windows;

internal sealed class PlayerTerminalManager(MainThread main)
{
    private static readonly TimeSpan OpenTime = TimeSpan.FromSeconds(30);
    private static readonly TimeSpan TitleTime = TimeSpan.FromSeconds(60);
    private static readonly TimeSpan PollTime = TimeSpan.FromMilliseconds(50);

    /// <summary>The window's list lays out changed rows in its own updates after a command.</summary>
    private static readonly TimeSpan LayoutTime = TimeSpan.FromMilliseconds(400);

    public void Run(Requester requester, RunInPlayerTerminalRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                Terminal terminal = await Open();
                int pid = terminal.GetPID();
                string folder = terminal.GetCurrentFolder();
                await Build(terminal, folder, request.ProgramName, request.Source);
                terminal.LaunchCommand(PosixPath.Join(folder, request.ProgramName));
                requester.Reply(new Reply.PlayerTerminal(new PlayerTerminalReply(pid)));
            }
        );
    }

    public void Capture(Requester requester, CapturePlayerTerminalRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                uDialog dialog = terminal.GetComponentInParent<uDialog>();
                await WaitUntil(
                    () =>
                        dialog != null
                        && dialog.TitleText.StartsWith(request.Title, StringComparison.Ordinal),
                    TitleTime,
                    () =>
                        "The window's title stayed \""
                        + (dialog == null ? "closed" : dialog.TitleText)
                        + "\", not one starting with \""
                        + request.Title
                        + "\""
                );
                await Task.Delay(LayoutTime);
                requester.Reply(new Reply.WindowImage(Render(terminal, dialog)));
            }
        );
    }

    public void SendKey(Requester requester, PressPlayerTerminalKeyRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                string key = request.Key;
                if (key.StartsWith("timed:", StringComparison.Ordinal))
                {
                    HelperScript helper = PlayerServerEx.Current.greyScriptHelper.helperScript[
                        request.Pid
                    ];
                    object program = GameMethod.AppLauncherProgram.GetValue(
                        helper.GetAppLauncher()
                    );
                    var interpreter = (GreyInterpreter)
                        program.GetType().GetField("interpreter").GetValue(program);
                    key =
                        key.Substring(6)
                        + ";"
                        + interpreter
                            .vm.GetRuntimeClock()
                            .Elapsed.TotalSeconds.ToString("R", CultureInfo.InvariantCulture);
                }
                if (key.StartsWith("up:", StringComparison.Ordinal))
                {
                    GameMethod.TerminalResetPollInput.Invoke(terminal, new object[] { true });
                    return new Reply.Applied();
                }
                bool isTap = !key.StartsWith("down:", StringComparison.Ordinal);
                if (!isTap)
                {
                    key = key.Substring(5);
                }
                GameMethod.TerminalUpdatePollInput.Invoke(
                    terminal,
                    new object[] { KeyCode.None, key }
                );
                if (isTap)
                {
                    GameMethod.TerminalResetPollInput.Invoke(terminal, new object[] { true });
                }
                return new Reply.Applied();
            }
        );
    }

    public void ToggleCanvas(Requester requester, TogglePlayerTerminalCanvasRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                foreach (Button button in terminal.GetComponentsInChildren<Button>(true))
                {
                    if (button.name == CanvasRegionBar.ToggleName)
                    {
                        button.onClick.Invoke();
                        return new Reply.Applied();
                    }
                }
                throw new InvalidOperationException("The Terminal has no canvas toggle");
            }
        );
    }

    public void Close(Requester requester, ClosePlayerTerminalRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                FindTerminal(request.Pid).CloseTaskBar();
                return new Reply.Applied();
            }
        );
    }

    /// <summary>As the start menu's Terminal entry does (<c>ItemMainMenu.OnClick</c>).</summary>
    private static async Task<Terminal> Open()
    {
        TaskCompletionSource<Terminal> newTerminal = new TaskCompletionSource<Terminal>();
        NewWindowEventHandler listener = window =>
        {
            if (window is Terminal terminal && !terminal.IsInternalBash())
            {
                newTerminal.TrySetResult(terminal);
            }
        };
        WindowHandler.AddNewWindowListener(listener);
        try
        {
            InternalBash.Singleton.ProcesaLinea("Terminal.exe");
            if (await Task.WhenAny(newTerminal.Task, Task.Delay(OpenTime)) != newTerminal.Task)
            {
                throw new TimeoutException("No Terminal window opened");
            }
            Terminal terminal = newTerminal.Task.Result;
            await WaitUntil(
                terminal.IsBashReady,
                OpenTime,
                () => "The Terminal's bash never waited for a command"
            );
            return terminal;
        }
        finally
        {
            WindowHandler.RemoveNewWindowListener(listener);
        }
    }

    /// <summary>As the code editor's build button does (<c>GreyScriptHelperServer.BuildScriptServerRpc</c>).</summary>
    private static async Task Build(Terminal terminal, string folder, string name, string source)
    {
        int pid = terminal.GetPID();
        Task<Duplex.Message> result = Proxy.WaitForReceivedMessage(
            message =>
                message is GameProtocol.ShowNotificationClientRpc notification
                    && notification.WindowPid == pid
                || message is GameProtocol.CloseConnectionClientRpc connection
                    && connection.TerminalPid == pid,
            (int)OpenTime.TotalMilliseconds
        );
        PlayerClient.Singleton.SendData(
            new MessageServer(
                IdServer.BuildScriptServerRpc,
                folder,
                name,
                CompressString.StringCompressor.Zip(source),
                false,
                terminal.GetActiveUser(),
                pid
            )
        );
        switch (await result)
        {
            case null:
                throw new TimeoutException("The build of " + name + " didn't finish");
            case GameProtocol.CloseConnectionClientRpc failure:
                throw new InvalidOperationException(
                    "The build of " + name + " failed: " + failure.Message
                );
        }
    }

    private static Terminal FindTerminal(int pid)
    {
        return PlayerClient.Singleton.player.GetVentana(pid) as Terminal
            ?? throw new InvalidOperationException("No Terminal window has PID " + pid);
    }

    private static async Task WaitUntil(Func<bool> condition, TimeSpan time, Func<string> describe)
    {
        DateTime deadline = DateTime.UtcNow + time;
        while (!condition())
        {
            if (DateTime.UtcNow > deadline)
            {
                throw new TimeoutException(describe());
            }
            await Task.Delay(PollTime);
        }
    }

    private static WindowImageReply Render(Terminal terminal, uDialog dialog)
    {
        Canvas canvas = dialog.GetComponentInParent<Canvas>().rootCanvas;
        var content = (RectTransform)
            terminal.GetComponentInChildren<TerminalListAdapter>().transform.parent;
        using (CanvasRender render = new CanvasRender(canvas))
        {
            RectInt window = render.GetScreenArea(dialog.RectTransform);
            RectInt text = render.GetScreenArea(content);
            return new WindowImageReply(
                render.Read(window),
                dialog.TitleText,
                new ImageArea(
                    (uint)Math.Max(0, text.xMin - window.xMin),
                    (uint)Math.Max(0, window.yMax - text.yMax),
                    (uint)text.width,
                    (uint)text.height
                )
            );
        }
    }
}

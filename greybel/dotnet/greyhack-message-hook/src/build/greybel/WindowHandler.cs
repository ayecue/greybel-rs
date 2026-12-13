using System.Collections.Generic;
using System.Threading.Tasks;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol;
using HarmonyLib;
using NetworkMessages;
using Newtonsoft.Json;
using ProgramVisual;
using Typeport.Duplex;
using Message = Typeport.Duplex.Message;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    [HarmonyPatch(typeof(ProgramWindow))]
    public static class ProgramWindowProcesarPatch
    {
        [HarmonyPostfix]
        [HarmonyPatch("Procesar")]
        static void ProcesarPostfix(ProgramWindow __instance)
        {
            Ventana window = (Ventana)
                RelevantGameMemberTable.ProgramWindowVentana.GetValue(__instance);
            WindowHandler.EmitNewWindow(window);
        }
    }

    public delegate void NewWindowEventHandler(Ventana window);
    public delegate void WindowCloseEventHandler(WindowHandler handler);
    public delegate void WindowInputReadyEventHandler(WindowHandler handler);

    public class WindowHandler
    {
        private const int DefaultWaitMs = 1000;
        private const int RequestTimeoutMs = 10000;
        public static event NewWindowEventHandler NotifyNewWindow;

        public static void EmitNewWindow(Ventana window)
        {
            NotifyNewWindow?.Invoke(window);
        }

        public static void AddNewWindowListener(NewWindowEventHandler handler)
        {
            NotifyNewWindow += handler;
        }

        public static void RemoveNewWindowListener(NewWindowEventHandler handler)
        {
            NotifyNewWindow -= handler;
        }

        private static bool IsDeliveredTo(Message message, int pid)
        {
            return Proxy.Converter.GetWindowPids(message).Contains(pid);
        }

        /// <param name="isHidden">
        /// Hides the window as it opens, before the game shows it or adds it to the taskbar.
        /// </param>
        private static Task<Ventana> WaitForWindow(
            int pid,
            int timeoutMs = DefaultWaitMs,
            bool isHidden = false
        )
        {
            TaskCompletionSource<Ventana> tcs = new TaskCompletionSource<Ventana>();
            NewWindowEventHandler handler = null;
            System.Threading.CancellationTokenSource cts =
                new System.Threading.CancellationTokenSource();

            handler = (Ventana window) =>
            {
                if (window.GetPID() != pid)
                    return;
                if (isHidden)
                {
                    HiddenWindowTable.Hide(window);
                }
                cts.Cancel();
                tcs.SetResult(window);
                RemoveNewWindowListener(handler);
            };

            AddNewWindowListener(handler);

            Task.Delay(timeoutMs, cts.Token)
                .ContinueWith(
                    t =>
                    {
                        if (!t.IsCanceled && !tcs.Task.IsCompleted)
                        {
                            RemoveNewWindowListener(handler);
                            tcs.SetException(
                                new System.TimeoutException(
                                    $"Timeout waiting for window with PID {pid} after {timeoutMs}ms"
                                )
                            );
                        }
                    },
                    TaskContinuationOptions.ExecuteSynchronously
                );

            return tcs.Task;
        }

        public event WindowCloseEventHandler NotifyClose;
        public event WindowInputReadyEventHandler NotifyInputReady;

        private PlayerClient client;
        private Ventana window;
        private volatile bool inputReady = false;
        private string outputBuffer = "";
        private bool isDisposeComplete = false;
        private bool isCloseComplete = false;

        public static Task<WindowHandler> OpenWindow(
            PlayerClient client,
            string command,
            string user = ContextRegistry.RootUser,
            bool isHidden = false
        )
        {
            TaskCompletionSource<WindowHandler> tcs = new TaskCompletionSource<WindowHandler>();

            Task.Run(async () =>
            {
                // A new terminal's shell can show its prompt before the window exists, so before its handler listens.
                var promptPids = new System.Collections.Concurrent.ConcurrentDictionary<
                    int,
                    bool
                >();
                MessageReceivedEventHandler recordPrompt = candidate =>
                {
                    if (candidate is InputSentClientRpc input)
                    {
                        promptPids[input.WindowPid] = true;
                    }
                };
                Proxy.RegisterMessageListener(recordPrompt);
                try
                {
                    FileSystem.Carpeta folder = client
                        .player.pc.GetFileSystem()
                        .GetCarpetaUser(user);
                    string remoteNetId = client.player.pc.GetID();
                    InternalBash.Singleton.ProcesaLinea(command, remoteNetId, folder, user);

                    Message candidate = await Proxy.WaitForReceivedMessage(
                        (candidate) =>
                        {
                            return (
                                    candidate is SendCommandClientRpc
                                    || candidate is CloseConnectionClientRpc
                                    || candidate is SendOutputClientRpc
                                    || candidate is FailedDiskClientRpc
                                    || candidate is FailedProcessClientRpc
                                    || candidate is CloseProgramClientRpc
                                ) && IsDeliveredTo(candidate, InternalBash.Singleton.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for open window candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to open command: " + closeConnection.Message
                        );
                    }

                    if (!(candidate is SendCommandClientRpc sendCommandClientRpc))
                    {
                        throw new System.Exception("Unexpected candidate when opening command");
                    }

                    Ventana window = await WaitForWindow(
                        sendCommandClientRpc.Pid,
                        RequestTimeoutMs,
                        isHidden
                    );

                    if (window == null)
                    {
                        throw new System.Exception("Failed to open window for command: " + command);
                    }

                    var handler = new WindowHandler(client, window);
                    if (promptPids.ContainsKey(window.GetPID()))
                    {
                        handler.inputReady = true;
                    }
                    tcs.SetResult(handler);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
                finally
                {
                    Proxy.UnregisterMessageListener(recordPrompt);
                }
            });

            return tcs.Task;
        }

        public WindowHandler(PlayerClient client, Ventana window)
        {
            this.client = client;
            this.window = window;

            InitializeListeners();
        }

        private void InitializeListeners()
        {
            Proxy.RegisterMessageListener(ReceiveMessage);
        }

        private void ReceiveMessage(Message candidate)
        {
            if (!IsDeliveredTo(candidate, window.GetPID()))
                return;
            switch (candidate)
            {
                case InputSentClientRpc _:
                {
                    Logger.Log("InputSentClientRpc received, marking input as ready");
                    inputReady = true;
                    NotifyInputReady?.Invoke(this);
                    break;
                }
                case PrintSentClientRpc printMessage:
                {
                    Logger.Log("PrintSentClientRpc received, appending output");
                    outputBuffer += StringCompressor.Unzip(printMessage.ZipOutput);
                    break;
                }
                case CloseProgramClientRpc _:
                {
                    Logger.Log("CloseProgramClientRpc received, marking as disposed");
                    isCloseComplete = true;
                    NotifyClose?.Invoke(this);

                    if (!isDisposeComplete)
                    {
                        _ = Dispose();
                    }

                    break;
                }
            }
        }

        public int GetPid()
        {
            return window.GetPID();
        }

        public Task<FileSystem.Carpeta> GetFolder(string path)
        {
            if (isDisposeComplete)
                return Task.FromException<FileSystem.Carpeta>(
                    new System.Exception("WindowHandler is disposed")
                );
            if (isCloseComplete)
                return Task.FromException<FileSystem.Carpeta>(
                    new System.Exception("WindowHandler is closed")
                );

            TaskCompletionSource<FileSystem.Carpeta> tcs =
                new TaskCompletionSource<FileSystem.Carpeta>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    FolderContentsServerRpc request = new FolderContentsServerRpc(
                        path,
                        window.GetActiveUser(),
                        window.GetPID()
                    );
                    client.SendData(Proxy.Converter.Encode(request).ToGameMessage<MessageServer>());

                    Message candidate = await Proxy.WaitForReceivedMessage(
                        (candidate) =>
                        {
                            return (
                                    candidate is CloseConnectionClientRpc
                                    || candidate is UpdateWindowClientRpc
                                ) && IsDeliveredTo(candidate, window.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for folder contents candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to get folder content: " + closeConnection.Message
                        );
                    }

                    UpdateWindowClientRpc updateWindow = (UpdateWindowClientRpc)candidate;
                    FileSystem.Carpeta folder = JsonConvert.DeserializeObject<FileSystem.Carpeta>(
                        StringCompressor.Unzip(updateWindow.ZipFolder)
                    );

                    tcs.SetResult(folder);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public Task<bool> MoveFile(
            string sourcePath,
            string destinationDirectory,
            string destinationFileName
        )
        {
            if (isDisposeComplete)
                return Task.FromException<bool>(new System.Exception("WindowHandler is disposed"));
            if (isCloseComplete)
                return Task.FromException<bool>(new System.Exception("WindowHandler is closed"));

            TaskCompletionSource<bool> tcs = new TaskCompletionSource<bool>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    CheckMoveFileServerRpc request = new CheckMoveFileServerRpc(
                        destinationDirectory,
                        sourcePath,
                        destinationFileName,
                        window.GetRemoteNetID(),
                        false,
                        true,
                        window.GetActiveUser(),
                        window.GetPID()
                    );
                    client.SendData(Proxy.Converter.Encode(request).ToGameMessage<MessageServer>());

                    Message candidate = await Proxy.WaitForReceivedMessage(
                        (candidate) =>
                        {
                            if (candidate is SendPendingFoldersClientRpc pendingFolders)
                            {
                                if (
                                    pendingFolders.ZipEndCopy == null
                                    || pendingFolders.ZipEndCopy.Length == 0
                                )
                                    return true;

                                List<HelperScript.HelperCopyEnd> list =
                                    JsonConvert.DeserializeObject<List<HelperScript.HelperCopyEnd>>(
                                        StringCompressor.Unzip(pendingFolders.ZipEndCopy)
                                    );
                                HelperScript.HelperCopyEnd associatedEntry = list.Find(
                                    (item) => item != null && item.windowPID == window.GetPID()
                                );
                                return associatedEntry == null;
                            }

                            return (
                                    candidate is CheckInicioClientRpc
                                    || candidate is FailedDiskClientRpc
                                    || candidate is CloseConnectionClientRpc
                                ) && IsDeliveredTo(candidate, window.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for move file candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to move file: " + closeConnection.Message
                        );
                    }

                    if (!(candidate is SendPendingFoldersClientRpc))
                    {
                        throw new System.Exception("Unexpected candidate when moving file");
                    }

                    tcs.SetResult(true);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public Task<string> BuildScript(
            string scriptContent,
            string fileName,
            string path = "/",
            string user = ContextRegistry.RootUser,
            bool isImportable = false
        )
        {
            if (isDisposeComplete)
                return Task.FromException<string>(
                    new System.Exception("WindowHandler is disposed")
                );
            if (isCloseComplete)
                return Task.FromException<string>(new System.Exception("WindowHandler is closed"));

            TaskCompletionSource<string> tcs = new TaskCompletionSource<string>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    BuildScriptServerRpc request = new BuildScriptServerRpc(
                        path,
                        fileName,
                        StringCompressor.Zip(scriptContent),
                        isImportable,
                        user,
                        window.GetPID()
                    );
                    client.SendData(Proxy.Converter.Encode(request).ToGameMessage<MessageServer>());

                    Message candidate = await Proxy.WaitForReceivedMessage(
                        (candidate) =>
                        {
                            return (
                                    candidate is ShowNotificationClientRpc
                                    || candidate is CloseConnectionClientRpc
                                ) && IsDeliveredTo(candidate, window.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for build script candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to build script: " + closeConnection.Message
                        );
                    }

                    ShowNotificationClientRpc notification = (ShowNotificationClientRpc)candidate;

                    tcs.SetResult(notification.Message);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        /// <summary>
        /// Completes at the terminal's next input prompt, or at once while one waits. Fails when the window closes first
        /// or, unless <paramref name="timeoutMs"/> is <see cref="System.Threading.Timeout.Infinite"/>, after it.
        /// </summary>
        public Task WaitForPrompt(int timeoutMs)
        {
            if (isDisposeComplete)
                return Task.FromException(new System.Exception("WindowHandler is disposed"));
            if (isCloseComplete)
                return Task.FromException(new System.Exception("WindowHandler is closed"));
            if (!(window is Terminal))
                return Task.FromException(new System.Exception("Window is not a terminal"));
            if (inputReady)
                return Task.CompletedTask;

            var tcs = new TaskCompletionSource<bool>(
                TaskCreationOptions.RunContinuationsAsynchronously
            );
            var cts = new System.Threading.CancellationTokenSource();
            WindowCloseEventHandler closeHandler = null;
            WindowInputReadyEventHandler inputReadyHandler = null;
            void RemoveHandlers()
            {
                cts.Cancel();
                NotifyClose -= closeHandler;
                NotifyInputReady -= inputReadyHandler;
            }
            closeHandler = _ =>
            {
                RemoveHandlers();
                tcs.TrySetException(
                    new System.Exception("The window closed before the terminal's prompt")
                );
            };
            inputReadyHandler = _ =>
            {
                RemoveHandlers();
                tcs.TrySetResult(true);
            };

            NotifyClose += closeHandler;
            NotifyInputReady += inputReadyHandler;

            if (timeoutMs != System.Threading.Timeout.Infinite)
            {
                Task.Delay(timeoutMs, cts.Token)
                    .ContinueWith(
                        delay =>
                        {
                            if (delay.IsCanceled)
                                return;
                            RemoveHandlers();
                            tcs.TrySetException(
                                new System.TimeoutException(
                                    $"The terminal showed no prompt within {timeoutMs} ms"
                                )
                            );
                        },
                        TaskContinuationOptions.ExecuteSynchronously
                    );
            }

            return tcs.Task;
        }

        public Task<ScriptExecutionResult> RunScriptInTerminal(string command)
        {
            if (isDisposeComplete)
                return Task.FromException<ScriptExecutionResult>(
                    new System.Exception("WindowHandler is disposed")
                );
            if (isCloseComplete)
                return Task.FromException<ScriptExecutionResult>(
                    new System.Exception("WindowHandler is closed")
                );

            TaskCompletionSource<ScriptExecutionResult> tcs =
                new TaskCompletionSource<ScriptExecutionResult>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    await WaitForPrompt(RequestTimeoutMs);

                    inputReady = false;
                    InputUserServerRpc inputUserRequest = new InputUserServerRpc(
                        StringCompressor.Zip(command),
                        window.GetPID()
                    );
                    client.SendData(
                        Proxy.Converter.Encode(inputUserRequest).ToGameMessage<MessageServer>()
                    );

                    Logger.Log($"Sent command to terminal: {command}");

                    await WaitForPrompt(System.Threading.Timeout.Infinite);

                    var result = new ScriptExecutionResult { Output = outputBuffer };
                    outputBuffer = "";

                    tcs.SetResult(result);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public Task<bool> Close()
        {
            if (isDisposeComplete)
                return Task.FromException<bool>(new System.Exception("WindowHandler is disposed"));
            if (isCloseComplete)
                return Task.FromResult(true);

            TaskCompletionSource<bool> tcs = new TaskCompletionSource<bool>();

            ThreadingHelper.Instance.StartSyncInvoke(() =>
            {
                try
                {
                    window.CloseTaskBar();
                    tcs.SetResult(true);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public async Task Dispose()
        {
            if (isDisposeComplete)
                return;
            await Close();
            isDisposeComplete = true;
            Proxy.UnregisterMessageListener(ReceiveMessage);
        }
    }

    public class ScriptExecutionResult
    {
        public string Output { get; set; } = "";
    }
}

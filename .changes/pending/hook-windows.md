---
duplex/greyhack: minor
duplex/greyhack-test-support: patch
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: patch
dotnet/GreyHackTestSupport: minor
rs/greybel-deploy: minor
rs/greybel-builder: minor
rs/greybel-runtime: minor
rs/greyhack-message-hook-client: major
---

- The message hook adds Greybel's icon to the tray of Grey Hack's top bar, with a badge and a menu for the ongoing deploys and runs. Its windows are the hook's own, drawn on the player's client: the game's server and other players never see them.
- Greybel's windows and menu use Grey Hack's window frames, controls and theme colors. Applying another game theme also recolors the run monitor.
- Builds, imports and asset syncs open an installer window with the project's name as title, the current file, progress and Cancel; it closes 8 seconds after success. The code editor and the terminal that run the deploy script are hidden and do not take the focus from the player's windows.
- Choosing an in-game run in the menu opens its run monitor (single-player): running, waiting for input, paused at a line or ended, the time since the start, and a read-only view of the program's terminal with its canvas, drawn as frame captures draw it. Stop ends the run as Greybel's stop does, and Greybel sees `ContextDisposalRpc`; the monitor collapses to its title bar.
- About Greybel shows the hook's version, the `protocols/greyhack` version, the game's version and mode, the listen address, the count of connections, the enabled features and the ongoing deploys and runs.
- The deploy script's session starts its writes with a `Plan` command (schemas/deploy 1.0), which the script prints as a `Plan { write_count }` progress line before the first `Write`: the count of files the deploy writes, assets included. The builder takes the total of its `Write` progress from it.
- greyhack protocol 2.0: `DeploySessionRpc` takes an optional `title`, which the installer window shows. The builder sends the project folder's name, or the entry's file name without a project; imports send their root folder's name and in-game runs their project's or entry's.
- greyhack-test-support: `QueryHookRpc`, `OpenHookMenuRpc`, `PressHookMenuEntryRpc`, `PressHookButtonRpc` and `CaptureDesktopRpc` read and press the tray icon, its menu and the hook's windows and capture the screen, the tray or one window (`Reply.HookState`); `ApplyThemeRpc` applies one of the game's built-in themes without saving it, and the next player setup restores the theme before.

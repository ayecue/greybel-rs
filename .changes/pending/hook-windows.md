---
duplex/greyhack: minor
duplex/greyhack-test-support: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: patch
dotnet/GreyHackTestSupport: minor
rs/greybel-deploy: minor
rs/greybel-builder: minor
rs/greybel-runtime: minor
rs/greyhack-message-hook-client: major
---

- The message hook adds Greybel's icon to the tray of Grey Hack's top bar, after the chat icon. Its badge counts the ongoing deploys and in-game runs, and its menu lists the About Greybel entry, the ongoing runs (program name, state, time since the start) and the ongoing deploys (project, progress). The windows it opens are the hook's own, drawn on the player's client: the game's server and other players never see them and they use no RAM of the player's computer.
- Greybel's windows and menu look like the game's own: they take the window frame, glow outline, title bar (Greybel's logo, the title, the minimize and close buttons), viewport frame and dialog buttons of the game's windows, the progress bar of its file copy window and the entries of its context menu from the game's prefabs, and color them as the game colors its windows from the theme. Applying another theme in the Appearance settings recolors them, the run monitor's terminal view included.
- Every import, build and asset sync opens an installer window: the project's name in its title, the file being written, a bar of the files written out of the files the deploy writes, and Cancel. At the end it shows the deploy's counts or its failure, and it closes after 8 seconds unless the deploy failed. The code editor and the terminal that compile and run the deploy script are hidden and have no taskbar buttons; they no longer take the focus from the player's windows.
- Choosing an in-game run in the menu opens its run monitor (single-player): running, waiting for input, paused at a line or ended, the time since the start, and a read-only view of the program's terminal with its canvas, drawn as frame captures draw it. Stop ends the run as Greybel's stop does, and Greybel sees `DisposedContextRpc`; the monitor collapses to its title bar.
- About Greybel shows the hook's version, the `protocols/greyhack` version, the game's version and mode, the listen address, the count of connections, the enabled features and the ongoing deploys and runs.
- Stopping a deploy (Cancel, or Greybel's `DisposeDeploySessionRpc`) cancels the deploy script before closing its terminal: a terminal whose script waited in `user_input` didn't close, and the deploy never ended.
- The deploy script's session starts its writes with a `Plan` command (schemas/deploy 1.0), which the script prints as a `Planned { writes }` progress line before the first `Written`: the count of files the deploy writes, assets included. The builder takes the total of its `Written` progress from it.
- greyhack protocol 2.0: `DeploySessionRpc` takes an optional `title`, which the installer window shows. The builder sends the project folder's name, or the entry's file name without a project; imports send their root folder's name and in-game runs their project's or entry's.
- greyhack-test-support 1.1: `QueryHookRpc`, `OpenHookMenuRpc`, `PressHookMenuEntryRpc`, `PressHookButtonRpc` and `CaptureDesktopRpc` read and press the tray icon, its menu and the hook's windows and capture the screen, the tray or one window (`Reply.HookState`); `ApplyThemeRpc` applies one of the game's built-in themes without saving it, and the next player setup restores the theme before.
- **Upgrade:** `Client::start_deployment` takes the installer window's title as a second argument, `None` for none. `DeploySession::write_total` is removed; the `Planned` progress line carries the total.

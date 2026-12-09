# Grey Hack integration

Greybel talks to a running Grey Hack game through the
`greyhack-message-hook` BepInEx plugin. Running and debugging programs need
single-player; builds and imports also work in multiplayer. The setup tool installs BepInEx and
the plugin; the message proxy carries builds, imports, script contexts and the
debugger between the game and Greybel's CLI or editor.

For automated, isolated game sessions rather than your own game, see
[Game testing](game-testing.md).

## Prerequisites

- Grey Hack, installed through Steam.
- One of: the VS Code extension, the `greybel` CLI, or the `greyhack-setup`
  program from a `greyhack-setup-wizard` release.

The setup finds the game in the folder given with `--game`, then in
`GREY_HACK_PATH`, then in the Steam libraries containing app 605230. The game
folder is the one containing `Grey Hack.app`, `Grey Hack.exe`, or the Linux
executable and its data folder.

## Set up

`greybel doctor` checks the game's setup together with Greybel's programs and
daemon, and `greybel doctor --fix` installs what is missing with the defaults:
BepInEx 5, the message hook of this release, the `terminal-extension` feature
and the default port when none is set (see [the CLI](cli.md#doctor)). VS Code's
Overview shows the same checks in its **Health** pane, and the MCP
server has them as the `doctor` and `doctor_fix` tools.

For other choices, all three below use the same steps (the `greyhack-setup`
crate) and change nothing before you confirm:

- **VS Code:** run **Greybel: Set up Grey Hack**. It opens a tab laid out
  like the window below: the game's setup, with BepInEx, the message hook and
  the port preselected to complete it (the port from
  `greybel.createIngame.port`), then **Apply...** and review the changes. A port
  change also updates `greybel.createIngame.port`. The page loads Preact from
  `cdn.jsdelivr.net`. An import, build or run that can't reach the game shows
  the same command.
- **Window:** open `greyhack-setup` (`Grey Hack Setup.app` on macOS) from a
  `greyhack-setup-wizard` release, or run `make setup-wizard` in this
  repository. Choose BepInEx, the message hook, the port and the terminal
  extension, then **Apply...** and review the changes. Its **Greybel** card
  shows the doctor's checks of the toolchain store and the daemon; their fixes,
  such as installing the newest greybel in the toolchain store for VS Code and
  `greybel`,
  join the same review.
- **Command line:** `greybel game`, or `greyhack-setup` with a command:

```sh
greybel game status
greybel game bepinex install --bepinex 5
greybel game bepinex install --zip BepInEx_macos_universal_5.4.23.6.zip
greybel game hook install
greybel game configure --port 7777
greybel game configure --features terminal-extension
```

`hook install` installs the message hook of the release built from the same
commit as the tool, whose messages it understands; `--release latest` or
`--release <tag>` picks another release and `--assembly <file>` a local build.
`status` and the setup page show the installed hook's version. A hook of
another version than this Greybel's still connects, so runs, builds and imports
continue with a warning (in VS Code with a **Set up Grey Hack** button, once
per window); installing the message hook again updates it.
Each download is confirmed in the terminal; `--yes` downloads without
confirmation, and without a terminal nothing is downloaded. `--json` writes one
JSON object per line, named after the event: `{"progress":{"message":...}}`, then
`{"status":{...}}` or `{"done":{...}}` with the status report, or
`{"error":{"message":...}}`. The format is the typedef schema
[schemas/greyhack-setup/model.schema](../schemas/greyhack-setup/model.schema).
`greybel game remove-duplicate-steam-api` removes a `libsteam_api.dylib` in the
macOS game folder, which crashes the game under BepInEx.

BepInEx archives are checked against pinned SHA-256 hashes, and release plugin
downloads against GitHub's asset digest. Replacing or removing BepInEx changes
neither `BepInEx/plugins` nor `BepInEx/config`. `status` shows the Steam launch
option that macOS and Linux need to start the game with BepInEx.

### Build the plugin yourself

Set `GREY_HACK_PATH` to the game folder, or `GREY_HACK_MANAGED_PATH` directly to
its `Managed` folder, then run from `greybel/dotnet`:

```sh
make message-hook             # Release builds for BepInEx 5 and 6
make message-hook-bepinex5   # Only GreyHackMessageHook5.dll
make message-hook-bepinex6   # Only GreyHackMessageHook.dll
make message-hook-debug      # Debug builds of both
```

Install the resulting DLL with `greybel game hook install --assembly`, or copy only that
DLL into `BepInEx/plugins`. Do not add another `Newtonsoft.Json.dll`: the game
already supplies it. The output paths and test commands are in the
[message-hook README](../greybel/dotnet/greyhack-message-hook/README.md).

BepInEx 5 is the stable line; the setup currently pins 5.4.23.6. BepInEx 6 is
a prerelease line, currently pinned to 6.0.0-be.791. Its macOS build is x64
only, so on Apple Silicon the setup configures `run_bepinex.sh` to run the
game under Rosetta.

## Start the game and connect

Start Grey Hack with BepInEx enabled and enter single player. On macOS and
Linux, set the game's Steam launch option (Properties, Launch Options) to the
one `greybel game status` and `greybel doctor` show, `"<game folder>/run_bepinex.sh" %command%`,
or run `run_bepinex.sh` with the game executable as its argument from the game
folder. On Apple Silicon with BepInEx 5 the option is
`/usr/bin/arch -arm64 /bin/sh "<game folder>/run_bepinex.sh" %command%`.
`arch -arm64` starts the script, and with it the game, as a native Apple Silicon
program; without it Steam starts the script as an Intel program and the game
runs under Rosetta. Check a running
game with `vmmap --summary <pid> | grep "Code Type"` (`ARM64` is native). For
example, from the game folder:

```sh
./run_bepinex.sh "Grey Hack.app"       # macOS
./run_bepinex.sh "Grey Hack.x86_64"   # Linux; use the installed executable's name
```

The plugin starts its listener when the BIOS menu starts. Wait until the
player and desktop are available before importing, building or running. The
listener is bound to `127.0.0.1`, not a public interface. Its BepInEx setting
is `Port` in `BepInEx/config/GreyHackMessageHook.cfg`; pass the same value to
Greybel with `--port`.

## Import, build and run in the game

These commands use the current player's computer:

```sh
# Copy a local file or folder tree into the game without transpiling it.
greybel import main.src --ingame-directory /root/project --port 7777

# Build locally and create the deployment in Grey Hack.
greybel build main.src --create-ingame --ingame-directory /root/project --port 7777

# Compile during deployment, remove the deployed sources, and permit import_code at runtime.
greybel build main.src --create-ingame --ingame-directory /root/project \
  --auto-compile --allow-import --port 7777

# Build and launch a program in the live game.
greybel execute main.src --env-type in-game --port 7777

# Pass program parameters, or run with the terminal debugger.
greybel execute main.src --env-type in-game --port 7777 -p first second
greybel execute main.src --env-type in-game --port 7777 --debug --break main.src:10
```

`greybel build --create-ingame` also writes the ordinary local build output.
Imports, deployed builds and the assets of in-game runs are written by
Greybel's deploy script: the hook compiles it with a code editor and runs it in
a terminal it opens, both hidden from the player, and the script writes the
files as the player, so this works in multiplayer. The script requests its next commands with `user_input` prompts
that the hook responds to without showing them, and prints a progress line, which
the hook relays to Greybel and removes from the terminal, followed by a
sentence for a player watching the terminal. The hook logs the time of each
round trip (`[Deploy <id>] Input n (... characters) took ... ms`)
in BepInEx's log, which shows the cost of each multiplayer build step.
`--auto-compile` applies to the in-game deployment; use `--allow-import` only
when the compiled program needs runtime `import_code`. `greybel execute`
creates a script context through the hook and supports output, input,
breakpoints, stepping and evaluation. Project defaults in `greybel.json` and
`--profile` apply to these commands as they do to local builds and runs.

## Script windows in in-game runs

A program that Greybel runs in the game can open a script window
(`create_window`, Grey Hack 0.9.7442). The window doesn't appear on the game's
desktop: the game's changes to it reach Greybel through the hook, as the run's
prints do, and Greybel shows the window where it shows the run: a VS Code tab,
the CLI's browser page or the MCP result, drawn in the game's default theme.
The player's clicks, typing and close there go back to the game, whose own
script window code takes or drops each event, so the program sees what it
would see with the game's window. Addresses in the window are censored by the
player's Streaming Mode settings, which the hook reports when the run starts.
Programs the player starts in the game use the game's own window.

The hook's part:

- It closes a launched program's window when that program returns to its
  launcher, as the game's terminal does, so the launcher can open a window
  again.
- It closes the run's window when the run ends or crashes, so Greybel's window
  closes with it.
- A run waiting in `wait_event` shows as waiting for input in its run monitor
  and the tray panel, and in-game profiles count `wait_event` as waiting.
- On a game without script windows, the hook skips these steps and logs the
  game members it didn't find.

## Greybel's windows in the game

The hook adds an icon to the tray of the desktop's top bar, after the chat
icon. Its badge counts the ongoing deploys and in-game runs. A click opens a
panel below the icon, as the network icon opens its panel: the hook's version,
the game's version and mode, the `protocols/greyhack` version it serves, the
listen address with the count of connections and the enabled features, then the
ongoing jobs, which update while the panel is open: each run with its program
name, state and the time since its start, and each deploy with its project and
progress. A click outside the panel or on the icon closes it.

- **A deploy** brings its installer window to the front. Every import, build
  and asset sync opens one: the project folder's name (or the entry's file name
  without a project) in its title, a bar for each step of the deploy (checking
  the assets, deleting the removed ones, writing the files, compiling the
  programs, finishing) with its count or its outcome, and Cancel, which stops
  the deploy. A step with nothing to do shows so. The window closes at the end of
  a deploy without failure; after a failure or Cancel it stays on the failure
  until the player closes it. The code editor and the terminal that run the
  deploy script are hidden and have no taskbar buttons.
- **A run** (single-player) opens its run monitor: the state (running, waiting
  for input, paused at a line, ended), the time since the start and a read-only
  view of the program's terminal with its scene region. Stop ends the run as
  Greybel's stop does; closing the monitor doesn't.

The windows and the panel are built from the game's own parts: the window
frame, glow, title bar and buttons of the game's windows, the progress bar of
its file copy window and the rows of its network panel, with the current
theme's colors. The windows open and close with the animations of the game's
windows. Applying another theme in the Appearance settings recolors them
with the game's windows. They exist on the player's client only: the game's
server and other players never see them, and they use no RAM of the player's
computer.

## Message proxy and message format

The plugin contains the game-independent `greyhack-message-hook-proxy` and the
duplex core. Each TCP client gets a duplex channel using
`protocols/greyhack`:

```text
Greybel -> duplex channel -> MessageProxy -> Converter -> NetworkMessages.RpcMessage -> Grey Hack
Greybel <- broadcast to all channels <- MessageProxy <- Converter <- game notification
```

Client messages go to the current player client or to plugin deploy/context
handlers. Game notifications are broadcast, so clients correlate events by
fields such as `session_id` and `context_id` rather than assuming a response is
theirs.

The game's JSON message is an object with a numeric `method` and an
ordered `params` array:

```json
{"method":1011,"params":["context-id",1]}
```

It is not an `ID` plus `strValues`/`intValues` collections. Parameter order and
CLR types come from `NetworkMessages.RpcMessage.GetParam<T>()` calls in the
receiver, with constructor arguments supplying layouts for messages whose
receivers do not define one. Optional trailing parameters may be omitted, and
nullable parameters may be explicit JSON nulls. Conversion maps both an absent
optional and an explicit null to null rather than preserving distinct values.
Struct values are JSON objects using their game field names.

`RawMessage` represents that JSON in .NET. `Converter.Encode` and
`Converter.Decode(raw, sender)` translate between it and generated duplex
messages. `IsExtension` distinguishes plugin messages, and `GetWindowPids`
reads fields tagged `pid`. Game IDs are direction-specific: `Role.Client` is a
message to the game server and `Role.Provider` one to its client.

The contracts and generated protocol are maintained by
[`greyhack-util`](../greybel/dotnet/greyhack-util/README.md); the standalone
[proxy README](../greybel/dotnet/greyhack-message-hook-proxy/README.md) covers
its API and tests.

## Troubleshooting

| Symptom | Check |
|---|---|
| Connection refused or repeated connect attempts | Confirm the game reached the BIOS/single-player menu, BepInEx loaded `GreyHackMessageHook`, and the CLI/editor port matches `GreyHackMessageHook.cfg`. Only one process can listen on that loopback port. |
| Connected but no player, or a build cannot open its windows | Enter a game and wait for the desktop to finish booting; runs and debugging need single-player. Reconnect after returning to the menu. |
| Plugin missing or immediately fails | Match `GreyHackMessageHook5.dll` to BepInEx 5 and `GreyHackMessageHook.dll` to BepInEx 6. Remove the other major's hook build and any duplicate Newtonsoft.Json copied manually. Inspect BepInEx's `LogOutput.log`. |
| Game-version or missing-member warning | Re-extract contracts and rebuild against the installed game. Reflection/Harmony changes may also require plugin changes; run `make test-message-hook`. |
| BepInEx 6 does not start on Apple Silicon | Install BepInEx 6 with the setup, which makes the launcher run the game under Rosetta, or choose BepInEx 5. |
| A download was declined or no terminal is available | Confirm at the prompt or pass `--yes`; alternatively use `bepinex install --zip` or `hook install --assembly`. |

After a game update, the usual regeneration sequence is `make contracts` and
`make message-hook` in `greybel/dotnet`, followed by the C# binding regeneration
documented in the [message-hook README](../greybel/dotnet/greyhack-message-hook/README.md#protocol-and-updates).

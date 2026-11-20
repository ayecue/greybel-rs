---
duplex/greyhack: minor
duplex/builder: minor
rs/greyhack-message-hook-client: minor
rs/greybel-builder: minor
ts/greybel-builder: minor
rs/greybel-cli: patch
rs/greybel-mcp: patch
ts/greybel-vs: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: patch
---

Builds and imports into Grey Hack report their progress: each stage (sending the files, opening the game windows, creating the folders, creating the files, compiling, closing the windows) and, while files are sent and created, how many of how many and the last path. `greybel build --create-ingame` and `greybel import` show it on one updating line in a terminal, VS Code in its progress notification, and the MCP `import_into_game` tool as progress notifications. The message hook sends `BuildProgressRpc` (protocol `greyhack` 1.1); an older message hook reports no progress.

The message hook creates files five at a time, with a 50 ms pause between batches on online servers, and in single player runs the game's messages in arrival order as the game does. It ran them in parallel, where saves of one computer waited for each other in 100 ms steps; importing 250 files takes about 8 s instead of 9.5 s.

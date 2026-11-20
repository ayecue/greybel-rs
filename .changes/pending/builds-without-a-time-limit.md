---
rs/greybel-builder: patch
ts/greybel-vs: patch
dotnet/GreyHackMessageHook: patch
dotnet/GreyHackMessageHookProxy: patch
---

Builds and imports into Grey Hack no longer stop after 120 seconds, so projects with hundreds of files complete. A build ends when the connection's health checks find the game exited or frozen, or when the message hook finds the game's main thread ran nothing for 30 seconds. A build is disposed after a failure too, and the message hook disposes the builds of a connection that closes, so a stopped build creates no more files. VS Code shows builds and imports into the game with a Cancel button.

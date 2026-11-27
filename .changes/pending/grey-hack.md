---
duplex/greyhack: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackTestSupport: none
rs/greyhack-behaviour: patch
rs/greyhack-world-core: patch
rs/greyhack-world: patch
rs/greyhack-setup: minor
rs/greyhack-message-hook-client: minor
rs/greybel-runtime: minor
rs/greybel-builder: minor
rs/greybel-mcp: patch
rs/greybel-cli: patch
ts/greybel-runtime: minor
ts/greybel-builder: minor
ts/greybel-vs: minor
duplex/runtime: minor
duplex/builder: minor
dotnet/GreyHackMessageHookProxy: patch
rs/greybel-bundler: major
---

- Contracts are updated to Grey Hack 0.9.7398 (no message changed); the simulated world follows its permissions for recreated system logs, `/var/system.log` and `/etc/passwd`.
- Builds and imports into the game have no 120 s limit (they stop when the game exits or freezes), report progress per stage and file (greyhack 1.1 `BuildProgressRpc`), send up to 32 files ahead and run no folder-creation script; the message hook creates files five at a time and handles game messages in arrival order. 250 files take about 8 s instead of 9.5 s. VS Code shows a Cancel button.
- Greybel warns when the message hook has another version than it implements (runtime and builder 1.1 `HookVersionNotice`).
- The message hook closes the terminal and code editor windows a build opens; closing them failed before.
- **Upgrade:** `Deployment` has no `pre_script`.

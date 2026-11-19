---
rs/greyhack-setup: minor
rs/greyhack-message-hook-client: minor
rs/greybel-runtime: minor
rs/greybel-builder: minor
rs/greybel-mcp: patch
rs/greybel-cli: patch
ts/greybel-runtime: minor
ts/greybel-builder: minor
ts/greybel-vs: patch
duplex/runtime: minor
duplex/builder: minor
---

Greybel warns when Grey Hack's message hook has another version than the one it implements, and continues. The runtime and builder protocols 1.1 add `HookVersionNotice { version, target_version }` to the editor's messages; runs, in-game builds and imports report it after the hook's health check. VS Code shows it once per window with **Set up Grey Hack**, the CLI and MCP import print it. `greybel setup status` and the setup page show the hook's version, and a hook of another version reads as `otherHookVersion`, with the hook's download preselected.

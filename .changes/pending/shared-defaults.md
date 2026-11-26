---
duplex/greyhack: minor
duplex/daemon: patch
duplex/world: minor
rs/greyhack-message-hook-client: minor
rs/greyhack-setup: minor
rs/greybel-daemon-server: patch
rs/greybel-runtime-client: patch
rs/greybel-lsp: patch
ts/greybel-daemon-client: minor
ts/greybel-project: minor
ts/greybel-vs: patch
dotnet/GreyHackMessageHook: patch
dotnet/GreyHackTestSupport: none
---

The default ports and idle timeouts are protocol constants instead of numbers written in each language: the message hook's port 7777 is `DEFAULT_PORT` of greyhack protocol 1.1, the daemon's port 41741 and idle timeout of 600 seconds are `DEFAULT_PORT` and `DEFAULT_IDLE_TIMEOUT_SECONDS` of the daemon protocol, and a world server's idle timeout of 600 seconds is `DEFAULT_IDLE_TIMEOUT_SECONDS` of the new world protocol 1.1, which adds only the constant. The Rust `greyhack_message_hook_client::protocol::DEFAULT_PORT`, `greyhack_setup::hook::MessageHook::DEFAULT_PORT`, `DaemonAccess::DEFAULT_PORT`, `DAEMON_IDLE_TIMEOUT` and `greybel_runtime_client::DEFAULT_IDLE_TIMEOUT`, the TypeScript `DaemonAccess.DEFAULT_PORT` and the message hook's `Port` default read them. greyhack-message-hook-client's `Client` is in the default feature `client`; without it the crate has the protocol and its payloads only, which greyhack-setup uses. The setup status report has `defaultPort`, the port the hook listens on without a configured one.

greybel-vs's own settings are declared in `schemas/greybel-vs`, whose generated `ExtensionSettings` replaces the hand-written `Settings` interface, and the language server's feature and inlay-hint switches are tagged with the greybel-vs settings in `schemas/language-server`. The defaults, values and bounds of all of them in `package.json` come from the schemas, as for the settings that mirror `greybel.json`, and the tests check that the port and idle-timeout defaults are the protocol constants. greybel-project's `VsCodeSettingTable` takes the struct whose fields name the settings (default `Manifest`). The environment type's values are described, and the message-hook ports are bounded to 0–65535.

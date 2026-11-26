---
rs/greyhack-setup: major
rs/greybel-mcp: patch
rs/greyhack-setup-wizard: patch
ts/greybel-vs: patch
dotnet/GreyHackTestSupport: patch
---

`setup --json` and the setup's status are declared in the typedef schema `schemas/greyhack-setup/1.0.schema`. greyhack-setup's Rust types, greybel-vs' TypeScript types and the test support's C# types are generated from it, replacing the hand-written serde, TypeScript and `JsonElement` readers, where the TypeScript copy lacked `executable`, `plugins` and the readiness details.

Each line is an object named after its event: `{"progress":{"message":"…"}}`, `{"error":{"message":"…"}}`, `{"status":{…}}` and `{"done":{…}}` with the status report (`status`, `readinessText`, `bepinexReleases`, `hookRelease`), instead of a `type` field. `readiness` is an object named after its state (`{"NoHook":{}}`, `{"Ready":{"port":7777}}`) instead of a `kind` field, and BepInEx majors are written `"Stable"` and `"Beta"` instead of `5` and `6`. The MCP's `game_setup_status` and `game_setup` report the same JSON.

Upgrade notes: a program reading `setup --json` takes the event's name from the object's key instead of `type`, readiness from the key of `readiness` instead of `kind` (`noBepInEx` → `NoBepInEx`, `wrongHook` → `InvalidHook`, `ready` → `Ready`), and BepInEx 5 and 6 from `"Stable"` and `"Beta"`. Rust `GameStatus` paths are text (`folder`, `executable`, `duplicate_steam_api`), `Readiness`'s `assembly_name` and `target_version` are `String`, `GameStatus::report` is `create_report` returning `StatusReport`, and `BepInExMajor` parses `--bepinex 5` with `BepInExMajor::parse_number` instead of `FromStr`, which now reads `Stable` and `Beta`.

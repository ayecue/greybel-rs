---
duplex/daemon: patch
rs/greybel-daemon-server: minor
rs/greybel-daemon-client: minor
rs/greybel-runtime-client: minor
rs/greyhack-world-host: minor
rs/greyhack-world-operations-web: minor
rs/greybel-cli: patch
ts/greybel-daemon-client: minor
ts/greybel-runtime-client: minor
ts/greybel-vs: patch
ts/greybel-editor-web: patch
---

Services of a task have a scope: `ServiceUse.scope` is `Shared` or `Task`, and the daemon starts a task-scoped service for the task alone and stops it when the task ends, so `--own-world` no longer needs a key of its own or an idle timeout. `ServiceUse.endpoint_argument` (such as `--world`) replaces the `arguments` with their `{address}` text, and `ServiceInfo.address` became `endpoint`. The new daemon request `ConnectService` relays a connection's channels to a running service, on a machine and in a web worker alike, and every client resets a world through it with the world-host `Reset`: VS Code no longer runs `greybel world reset`, and VS Code for the Web and the web editor generate the world again instead of stopping its server. `WorldService::address` became `endpoint`.

`greyhack-world-host`'s `WorldHost` (feature `host`) is the platform-neutral world with its connections and resets, over a `WorldSource`; the machine's world server (`LoopbackWorldServer`, formerly `WorldHost`) and the web worker's (`greyhack-world-operations-web`, which now answers the world-host protocol) both use it. The new TypeScript package `greybel-runtime-client` has `WorldServiceDescription`, which VS Code and the web editor share, and a fixture test checks that it describes world services as the Rust `WorldService` does.

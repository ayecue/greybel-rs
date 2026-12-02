# greyhack-browser-bridge

The native library of the [browser plugin](../../dotnet/greyhack-browser/README.md): renders HTML with
[Ultralight](https://ultralig.ht) 2.0 for C#. It replaces the earlier C++ `ulbridge`.

- **Loading:** Ultralight's libraries are loaded at run time from the plugin folder (`libloading`), never linked:
  the crate builds and its unit tests run without the SDK.
- **Threads:** one render thread owns every Ultralight object, runs the plugin's commands and renders at 60 frames
  per second while views exist. Ultralight supports one renderer per process, so stopping destroys the views and
  the renderer remains for the next start.
- **Frames:** after each render, changed views are copied in Unity's layout (BGRA, bottom row first). The plugin copies a
  frame straight into its texture's memory when it changed.
- **Events:** load stages, console messages, cursor changes, logs and commands are queued and read by the game's main
  thread with `greyhack_browser_next_event`; no callbacks cross into C#.
- **Commands:** pages call `__ulb_nc__(token, name, argument)`. The function is defined read-only before any of the
  page's scripts run, and only the view's random token is accepted.

## Blocked network requests

The free Ultralight edition never calls its network-request callback, so the bridge blocks requests itself:

- Every page the plugin loads starts with a `Content-Security-Policy` that allows only local `file:`, `data:` and
  `blob:` content and no connections, frames, forms or base URLs, and with DNS prefetching off. A page can add
  policies but not relax or remove this one.
- A main-frame navigation to anything but `file:`, `about:`, `data:` or `blob:` is stopped.
- Ultralight's file system serves only its `resources/` and the `.imgsrc` files of registered images, so a page can't
  load another page without the policy.
- New windows and downloads are refused, and views use a session that stores nothing on disk.

`tests/ultralight.rs` makes 35 kinds of requests from pages against a local server and checks that none arrives.
Without the bridge's protection, 24 of them reach the server.

## C# bindings

`src/exports/` is the C ABI. `tests/cs.rs` generates the plugin's
[`NativeMethods.g.cs`](../../dotnet/greyhack-browser/src/native/NativeMethods.g.cs) from it with csbindgen; set
`UPDATE_CS=1` to regenerate it.

## Tests

```sh
cargo nextest run -p greyhack-browser-bridge
# With Ultralight: .github/scripts/download-ultralight.sh extracts the pinned SDK.
../../.github/scripts/download-ultralight.sh macos-arm64 /tmp/ultralight
ULTRALIGHT_SDK=/tmp/ultralight cargo nextest run -p greyhack-browser-bridge --features ultralight
```

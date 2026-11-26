---
ts/greybel-vs: patch
ts/greybel-lsp-web: patch
rs/greyhack-world-operations-web: patch
---

Where the extension's native programs can't run, as on Android (VSCodroid), which refuses to run files in an app's own folders, the desktop extension runs the WebAssembly language server, builder, runtime and world in Node workers instead of failing with `spawn … EACCES`. The world then belongs to the window and isn't saved, and importing into, setting up or running in Grey Hack isn't available; a notice says so once for each reason the native programs can't run.

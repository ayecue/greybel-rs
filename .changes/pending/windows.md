---
rs/greybel-daemon-server: patch
rs/greybel-daemon-client: patch
rs/vscode-uri: minor
rs/greybel-interpreter: patch
rs/greybel-transpiler: patch
rs/greybel-runtime: patch
rs/greybel-documents-fs-provider: patch
rs/greybel-mcp: patch
rs/typedef-rs: patch
rs/typedef-schema: patch
greybel-vs: patch
dotnet/GreyHackTestSupport: minor
---

Greybel builds, runs and tests on Windows:

- A daemon started by `greybel` doesn't inherit the command's standard streams, so readers of the command's output aren't kept waiting until the daemon exits. Stopping a task ends its descendants (Job Objects).
- Paths inside programs use `/` (`Uri::slash_fs_path`, `Uri::slash_label`): source names, source maps and `import_code` paths. `Uri` compares drive letters case-insensitively and accepts `\\?\` paths.
- Binaries reserve 8 MiB for the main thread; `greyhack-setup` no longer requests elevation (`asInvoker`).
- reman runs task commands with `sh -c` on every platform.
- The game tests run on Windows.

---
rs/greybel-daemon-server: patch
rs/greybel-daemon-client: patch
rs/vscode-uri: minor
rs/greybel-documents: patch
rs/greybel-bundler: patch
rs/greyhack-setup: patch
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
rs/greybel-builder: patch
rs/greybel-cli: patch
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
- Paths compare drive letters without case everywhere a folder is matched (project files, file patterns, import labels and completion, builds, VS Code share/build/create-manifest), so `C:` and `c:` are the same folder.
- A build whose files lie on different drives fails with "no common folder" instead of writing output paths that start with a drive letter (joined onto the output folder, such a path replaced it and the build overwrote its sources).
- `greybel setup` refuses to install or remove BepInEx or the message hook while Grey Hack is running, instead of failing halfway on locked files.
- `greybel ui` opens URLs containing `&` correctly; MCP accepts `.\` entries and `\` in relative source-map paths.
- Completing an import that starts with `/` inserts the path from the project folder, not the file-system path (all platforms).
- Checkouts use LF line endings (`.gitattributes`); binary formats are marked explicitly.

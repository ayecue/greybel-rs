---
rs/greybel-builder: minor
rs/greybel-documents-fs-provider: minor
rs/greybel-mcp: minor
rs/greybel-io-terminal: none
rs/greybel-io-web: none
rs/greyhack-message-hook-client: none
rs/greybel-cli: none
rs/duplex-core: none
---

`greybel_builder::build` became `BuildRun::new(message, observer).run(files)`, `transform` became the builder protocol's `Transform::run`, and `import` became `ImportRun::new(message, observer).run(files)`. `greybel_mcp::serve(options)` became `Server::new(options).serve_stdio()`. The test-support mock hook's `reply` became `MockMessageHook::reply`.

`FsProvider::current_folder()` gives the folder the process runs in, which the CLI and MCP use instead of their own `CurrentFolder` and `RequestProject::current_folder`.

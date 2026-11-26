---
rs/asset-bundle: none
rs/greyhack-text-mesh-assets: none
rs/greyhack-world-assets: none
rs/scheduler: none
rs/vscode-uri: none
rs/mono-dictionary: none
rs/mono-number: none
rs/mono-string: none
rs/text-mesh-ansi: none
rs/text-mesh-canvas: none
rs/text-mesh-font: none
rs/text-mesh-html: none
rs/text-mesh-layout: none
rs/text-mesh-setup: none
---

The Rust lock files resolve every registry package to one version: `cargo reman dependencies check`, a lint task, fails when the lock files of one language have a package at several semver-compatible versions, and `cargo reman dependencies update` moves them to the newest, together with the packages that require their exact versions. All lock files moved to the newest versions any of them had, including wasm-bindgen 0.2.130; install `wasm-bindgen-cli` 0.2.130 for the WebAssembly tests. The libraries named here only changed in the lock files.

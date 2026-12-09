# Development

## Prerequisites

Install the tools required by the workspaces you modify:

- Rust and Cargo.
- The nightly Rust toolchain with `rustfmt` for the repository's import and impl-item formatting rules.
- [cargo-nextest](https://nexte.st) and [cargo-insta](https://insta.rs).
- Node.js and pnpm for TypeScript packages.
- The .NET SDK for C# projects and proxy tests.
- `wasm-bindgen-cli` for WebAssembly tests.

```sh
rustup toolchain install nightly --component rustfmt
rustup target add wasm32-unknown-unknown
cargo install --locked cargo-nextest cargo-insta
cargo install --locked wasm-bindgen-cli --version 0.2.130
make install
```

`make install` runs `pnpm install` in the TypeScript workspaces and restores .NET tools.

## Development programs

A build names the toolchain its programs belong to `dev/<branch>`, after the checkout's branch at build time (the short commit on a detached HEAD, `dev/unknown` without git; characters other than letters, digits, `.`, `_` and `-` become `-`). Only the release workflow sets `GREYBEL_RELEASE_BUILD`, which names it by greybel-cli's version instead, so local programs never replace a release in the store. `greybel --version` prints the name, for example `greybel dev/main`.

```sh
make install-toolchain
```

`make install-toolchain` runs the `toolchain` task of `apps/rs/reman.toml`, which builds the programs (`TOOLCHAIN_PROFILE=debug` for the debug profile) and runs the built `greybel-daemon toolchain install --from <folder>`. That installs them into `toolchains/dev/<branch>` of the toolchain store (`GREYBEL_TOOLCHAINS`, otherwise `greybel/toolchains` in the user's data folder): it copies the programs into a new folder of the store and renames it into place, after stopping the daemons of the daemon folder that run `dev/<branch>` from the same store, as they lock its folder. `cargo reman generate` runs the same task. A development extension and a development `greybel` request their exact `dev/<branch>`; neither downloads it, updates it or updates the daemon, a missing one names this command, and the doctor reports it as a development build. A `greybel` built from a checkout installs its `dev/<branch>` from the programs beside it on first use. The daemon removes a `dev/<branch>` no app used for 30 days, as it removes versions.

## Repository checks

Run commands from the repository root. The `Makefile` invokes [reman](../tools/reman/README.md), which selects the relevant workspaces and packages.

| Command | Purpose |
|---|---|
| `make generate` | Rewrite generated Rust, TypeScript, C#, TextMate, and GreyScript files, then rebuild what reads them. Run it after changing a schema, protocol, or generator. |
| `make check` | Check that files agree with each other and that every project changed since the last release has a change file. |
| `make lint` | Run the repository's lint checks, including the schema and protocol history check. |
| `make format` | Apply the configured Rust, TypeScript, and C# formatters. |
| `make test-unit` | Run Rust source and doc tests, TypeScript tests, and .NET tests. |
| `make test-integration` | Run configured Rust integration, WebAssembly, proxy, and VS Code extension tests. |
| `make test` | Run unit and integration suites. |
| `make test-game` | Run tests in copies of Grey Hack under `target/`, cloned from the installation at `GREY_HACK_PATH`; the installation itself is never changed. |

Use `make help` to list language-specific targets. `REMAN_FLAGS` passes additional options to reman:

```sh
make test REMAN_FLAGS=--since
make lint REMAN_FLAGS=--dry-run
```

`--since` selects packages changed since the last release and their dependents.

## Individual workspaces

Rust workspaces build from their own directories:

```sh
cd greybel/rs
cargo nextest run --workspace
cargo test --workspace --doc
cargo clippy --workspace --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

The other Rust workspaces are `apps/rs`, `duplex/rs`, `typedef/rs`, `typecast/rs`, `text-mesh/rs`, `assets/rs`, `mono/rs`, and `common/rs`.

TypeScript workspaces use pnpm. Install shared dependencies first and applications last:

```sh
cd common/ts && pnpm install
cd ../../typedef/ts && pnpm install && pnpm test
cd ../../typecast/ts && pnpm install && pnpm test
cd ../../duplex/ts && pnpm install && pnpm test
cd ../../greybel/ts && pnpm install && pnpm test
cd ../../apps/ts && pnpm install && pnpm test
```

See the workspace READMEs for package-specific build and regeneration commands.

## Formatting

- Rust uses nightly rustfmt.
- TypeScript uses ESLint fixes and Prettier, including the repository's early-exit and padding rules.
- C# uses CSharpier; files excluded by `.csharpierignore` are not formatted.
- Generated `*.generated.ts` and `*.g.cs` files remain in generator output format.

Use `make format-rust`, `make format-ts`, or `make format-cs` to format one language. Use the corresponding lint target to check without editing.

## Build output

All Cargo workspaces share the repository's `target/` directory through `.cargo/config.toml`. TypeScript WebAssembly builds write to `target/wasm/`.

Binary and example names must be unique across Cargo workspaces because they share the same output directories.

## Change files

Every release-relevant change to a reman project requires a change file. This repository excludes tests, benchmarks, examples, and README files from release accounting:

```sh
cargo reman change rs/greybel-core:minor -m "Describe the change"
```

Use `major`, `minor`, or `patch` for released changes. Use `none` when no release is required:

```sh
cargo reman change rs/greybel-core:none -m "Update internal tests"
```

Run `cargo reman check` to find released projects with changes that no pending change file describes. See the [reman reference](../tools/reman/README.md) for change-file syntax and project identifiers.

## Releases

Prepare a release locally, review the commit, and push it to `main`:

```sh
cargo reman check
cargo reman plan
cargo reman release prepare
git commit -am "release"   # versions, changelogs, .changes/release.toml
git push
```

`plan` previews version changes. `release prepare` updates versions, changelogs, and the release record. Pushing a commit that changes `.changes/release.toml` starts the release workflow ([CI and releases](ci.md)); it runs `cargo reman release publish --draft`, builds and attaches each app's files, publishes greybel-vs to the marketplaces, and publishes the drafts once everything succeeded. Creating the tags and drafts, publishing the drafts, and publishing to the marketplaces each wait for approval in the run.

Use `--dry-run` before preparation or publishing to inspect the operations without applying them.

## Paths and generated files

Do not use relative `../` chains that leave a workspace to locate repository resources:

- Rust uses environment values configured in `.cargo/config.toml`, such as `PROTOCOLS` and `DUPLEX`.
- .NET uses properties from `Directory.Build.props`, including `GreybelRust`.
- TypeScript tests use `inject(name)` with paths configured by the workspace.

Generated protocols, TypeScript modules, and C# files are refreshed by their owning tests or build commands. Do not edit generated output without changing its source definition or generator.

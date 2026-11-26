---
rs/greybel-toolchain: major
rs/greybel-cli: patch
ts/greybel-vs: patch
---

The release feed's `latest.json` and `release.json` are declared in the typedef schema `schemas/greybel-release/1.0.schema`, which greybel-toolchain's Rust types and greybel-vs' TypeScript types are generated from, replacing two hand-written copies; the Rust one lacked `daemons` and the TypeScript one `tag`. Both check a feed against the schema: a SHA-256 is 64 lowercase hexadecimal digits. The JSON is unchanged.

Upgrade notes: Rust `ReleaseManifest` has `daemons` (empty when a feed has none), `ReleaseAsset::size` is `u32`, and the types read and write the feed with `ReleaseManifest::read` and `to_json` instead of serde.

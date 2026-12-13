---
rs/greybel-cli: patch
rs/greybel-editor-service: patch
ts/greybel-vs: patch
ts/greybel-editor-web: patch
dotnet/GreyHackMessageHook: patch
dotnet/GreyHackMessageHookProxy: patch
dotnet/GreyHackTestSupport: patch
ts/greyhack-world-operations: patch
---

- The `io` protocol is 2.0 and no longer supports 1.x. Editors and programs can connect only when both use this release or later. Saved data and the other protocols are unchanged.
- Each editor starts programs from its own release range. An `io` compatibility change starts a new range, so editors never start programs with an incompatible `io` major.

---
ts/greybel-vs: none
---

`cargo reman generate` runs the new `generate` suite, then `build`: every crate's generated TypeScript, C# and TextMate files are rewritten, greybel-vs-assets' copies are written, greybel-vs's `dist/bin` is rebuilt, and the TypeScript packages are built after them; `--since` limits it to changed packages and their dependents. `scripts/build-binaries.cjs` shuts down a daemon running from `dist/bin` over the daemon-host protocol before it replaces the programs.

---
rs/greybel-type-analyzer: major
rs/greybel-lsp: patch
---

In a file that several programs run, such as a library that two entries include, hovers, completions, signature help, inlay hints, the call hierarchy's start and the code actions now cover every program instead of the one whose entry sorts first. A hover whose type differs between the programs shows each type followed by `(when run from …)`, as diagnostics do; completions and code actions offer the names of every program once; signature help lists the signature of each program; a type hint shows the union of the types, such as `: number or string`.

Upgrade note: `Analyzer::signature_help` returns `Vec<SignatureHelp>`, one signature per distinct signature of the programs, instead of `Option<SignatureHelp>`.

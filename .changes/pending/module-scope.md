---
rs/greybel-type-analyzer: minor
rs/greybel-project: minor
ts/greybel-project: minor
ts/greybel-vs: patch
rs/greybel-mcp: patch
ts/greybel-api-reference-web: patch
---

- **`module-top-level-read`:** the build runs a module loaded with `#import` inside a function, so its top-level names are locals of that function, and a function nested two or more levels below the top level can't read them (Grey Hack reports `Undefined Identifier`). The analyzer now reports such a read as an error in files that another file of the project imports with `#import`, including code they `#include`, instead of `Cannot find`: `"term" is a top-level name of this module; Greybel wraps every imported module in a function, so a function nested inside "create" only sees its own locals, the locals of "create" and globals. Read "term" in "create" and pass it on, or assign it to globals (globals.term = term).` A file that nobody imports keeps main-file behaviour, where top-level names are globals; a file that is an entry and also imported gets the error for the programs that import it.
- **`module-global-read`:** when the entry file assigns a global of the same name, the read finds that global and works, and the analyzer reports a warning instead: the read breaks when the entry file no longer assigns the name or assigns something else to it.
- **`unreachable-local`:** reading a local of a function two or more levels up, which fails in Grey Hack, is an error with its own code and message instead of `Cannot find`: `"count" is a local of "make_counter"; a function sees its own locals, the locals of the function that defined it and globals.`
- The three codes are accepted by `greybel.json`'s `diagnostics` and the VS Code setting. The guide's modules chapter explains the rule with an example, and the `greyscript-coder` skill names it.

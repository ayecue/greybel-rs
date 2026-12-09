---
rs/greybel-core: patch
rs/greybel-transpiler: patch
rs/greybel-type-analyzer: major
---

- An `export` in a file that a module includes adds to the module's `module.exports` instead of replacing it, so the exports written before the `#include` remain, in the simulator, in builds and in `check`.
- A built module that exports nothing gives `#import` an empty map, as in the simulator, instead of `null`.
- `MapOrigin::Exports` is the type analyzer's origin of the `module.exports` map that a module starts with.

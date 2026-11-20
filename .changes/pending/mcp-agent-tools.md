---
rs/greybel-mcp: minor
rs/greybel-cli: minor
rs/greybel-runtime-world: minor
rs/greybel-builder: minor
rs/greybel-bundler: minor
---

`greybel mcp` gains `run_tests` (cases of `params` and input checked against the terminal text and exit), `run_programs` (programs sharing one simulated world), `debug` (breakpoints with conditions, call stacks, variables and watch expressions at each stop), `repl_start`/`repl_evaluate`/`repl_end` (sessions that keep variables), `world` (the simulated world's player, networks, routers, services, devices and computers), `guide_search`/`guide_read` (the scripting guide) and `quick_fixes`/`apply_fix` (the analyzer's fixes); `build` warns about files longer than Grey Hack saves. `WorldSource::launch_shared_worlds` gives several launches one world; `greybel_builder::GameFileLimit` checks the per-file limit, replacing `BuildOutput::find_oversized_file`.

---
duplex/greyhack: major
duplex/builder: minor
duplex/runtime: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: patch
rs/greybel-deploy: minor
rs/greybel-bundler: major
rs/greybel-builder: minor
rs/greybel-runtime: minor
rs/greybel-project: minor
rs/greyhack-message-hook-client: major
rs/greyscript-intrinsics: major
rs/greybel-library: minor
rs/typecast-termbase-greyscript: major
rs/greybel-cli: minor
rs/greybel-mcp: minor
ts/greybel-builder: minor
ts/greybel-runtime: minor
ts/greybel-vs: minor
---

- Builds, imports and in-game asset sync run through one GreyScript deploy script (new crate `greybel-deploy`, schema `schemas/deploy`) that the message hook uploads, compiles through the code editor before opening the terminal, then runs as the player. The script requests batches of commands (`Check`, `Write`, `Compile`, `Cleanup`, `Finish`, `Plan`) through hidden `user_input` prompts and reports each step to Greybel; command lines over 2 MiB of UTF-8 go in parts, and each file is one `set_content`. Because it runs as the player, builds, imports and asset sync work the same in multiplayer.
- The deploy script prints a structured `Progress` line for each step, which the hook relays to Greybel and removes from the build terminal, followed by a plain sentence for a player watching it. The CLI, VS Code and MCP report each step as it happens (builder 2.0 `DeployProgress` with the new stages `Check`, `Deletion`, `Write`, `CompilationStart`, `CompilationEnd`, `Failure` and `Completion`, and `DeployReport` with `write_count`, `match_count`, `delete_count` and `compile_count`; `BuildResult.deploy` has the counts).
- The simulator runs the same deploy script against its world with the same commands, so simulated and in-game launches report assets alike: `Assets: 3 written, 22 unchanged, 1 deleted.`
- The `.greybel-assets` record lists the MD5 of each asset as Grey Hack's `md5` computes it; an asset whose copy in the game differs is written again.
- **Upgrade:** greyhack protocol 2.0 replaces `CreateBuildRpc`, `AddResourceToBuildRpc`, `AddScriptToBuildRpc`, `PerformBuildRpc`, `BuildStateServerRpc`, `DisposeBuildRpc` and their responses with `DeploySessionRpc`, `DeployInputRpc`, `DisposeDeploySessionRpc`, `DeployPromptRpc`, `DeployProgressRpc` and `DeployCompletionRpc`. The hook client's `Build`, `create_build`, `write_files`, `read_file` and `delete_file` give way to `Client::start_deployment` and `Deployment::run`. `greybel-bundler` no longer exports `AssetRecord`, `AssetUpload` or `Deployment`, and the installer no longer writes the asset record. greyscript-intrinsics drops `WorldFileWriter` and exports `SingleSourceProvider`.

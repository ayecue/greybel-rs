# CI and releases

GitHub Actions runs reman's tasks, deploys the sites and the editor service, and releases the apps. The workflows
are in `.github/workflows`; `.github/actions/setup` installs the toolchains, caches and packages each job needs, and reman and typeport at the versions of `tools.toml`.

## CI (`ci.yml`)

Runs on pull requests, on pushes to `main` and manually.

| Job | Runs |
|---|---|
| `changes` | `reman check --since <base>` and `reman impact --since <base>` |
| `lint` | `reman lint --task rustfmt --task clippy --task format --task generated --task typeport-generated --task histories --task csharpier`: `generated` runs each TypeScript package's `generate` script with `--check`, failing when a generated file such as greybel-vs's `package.json` settings is stale; `typeport-generated` fails when a file of `typeport.toml` is, and `histories` when a protocol or schema model differs from its history |
| `rust` | `reman test unit integration --language rust`, with `NEXTEST_FAILURE_OUTPUT=immediate-final` so each workspace's run repeats the output of its failed tests at its end |
| `dotnet` | `reman test unit --language dotnet` |
| `typescript` | `reman run build --language typescript`, Playwright's Chromium (`reman run install --task browsers`), the TypeScript unit tests, greybel-vs in VS Code (desktop and web, under xvfb), and the production builds of the sites as the `sites` artifact |
| `deploy` | `deploy.yml`, once the jobs above passed |

`<base>` is a pull request's base commit, or for a push the commit of `main`'s last successful CI run, so the changes
of a failed or cancelled run are tested and deployed again by the next push. Pull requests and pushes run only the jobs and
tasks of the projects their changes reach; running CI manually runs everything. Tests against the installed game (`reman
test game`) are not part of CI.

A test that fails only under load can be repeated locally with nextest's stress options, for example
`cargo nextest run -p greybel-cli --stress-count 10` (every test of the package, ten times) or with `-E 'test(name)'` for
one test; running a CPU load beside it (such as a second suite) reproduces a busy CI machine.

## Deploy (`deploy.yml`)

CI deploys what its push reaches, or every site and the service when CI is run manually. Run by hand
(**Actions → Deploy → Run workflow**), `deploy.yml` builds the chosen sites itself and deploys them without CI's tests.

- **The `.wasm` files** of greybel-editor-web and greybel-api-reference-site go to DigitalOcean Spaces:
  `https://greybel-assets.fra1.digitaloceanspaces.com/wasm/<name>-<hash>.wasm`. CI builds the sites with
  `WASM_BASE_URL` set, which points their `.wasm` URLs there (each `vite.config.ts`; test builds are not affected).
  `.github/scripts/upload-wasm.sh` uploads them brotli-compressed (`Content-Encoding: br`, `Content-Type:
  application/wasm`, cached for a year), skips files already uploaded and never deletes any, so pages built before
  still load theirs.
- **The sites** (greybel-editor-web, greybel-api-reference-site and greybel-home-site, the page of
  main.greyscript.org) go to Netlify with `netlify deploy`, without the `.wasm` files. Pushes to `main` deploy to
  production once approved (environment `netlify`, which also covers the `.wasm` upload); pull requests from this
  repository get a preview (`pr-<number>`, environment `netlify-preview`, no approval), linked in a pull request
  comment.
  Previews call the production editor service, whose `ALLOWED_ORIGINS` doesn't list them, so saving fails there.
- **greybel-editor-service** is deployed by `doctl apps create-deployment` once approved (environment
  `digitalocean`), which makes App Platform build `main` (`apps/rs/greybel-editor-service/deploy/app.yaml`,
  `deploy_on_push: false`). Pull requests don't deploy it.

## Releases (`release.yml`)

Runs when a push to `main` changes `.changes/release.toml`, which `reman release prepare` writes
([Development](development.md#releases)), and manually.

1. **publish:** once approved (environment `github-release`), `reman release publish --draft` tags each app
   whose version is not released yet and creates a draft release from its changelog section.
2. **native:** builds `greybel`, `greybel-lsp` and, for its own release, `greyhack-setup` for each platform. Linux
   uses `cargo zigbuild` against glibc 2.28 (VS Code's minimum) or musl. greybel-vs carries no native programs: it
   downloads the greybel release of greybel-cli's version from Spaces.
3. **The apps' files:**

   | Release | Files |
   |---|---|
      | greybel-vs | `greybel-vs-<version>.vsix`, one package for every platform and VS Code for the Web |
   | greybel-cli | `greybel-<version>-<rust target>.tar.gz`, `.zip` for Windows |
   | greybel-lsp-stdio | `greybel-lsp-<version>-<rust target>.tar.gz`, `.zip` for Windows |
   | greyhack-setup-wizard | `greyhack-setup-wizard-<version>-<rust target>.tar.gz`, `.zip` for Windows, with `greyhack-setup`; on macOS in `Grey Hack Setup.app`; for musl without its window |
   | greyhack-message-hook | `GreyHackMessageHook5.dll` (BepInEx 5) and `GreyHackMessageHook.dll` (BepInEx 6) |
   | greyhack-browser | `greyhack-browser-<version>-<windows-x64\|linux-x64\|macos>-bepinex<5\|6>.zip`, each with the plugin, the bridge, Ultralight's libraries (universal on macOS), its resources and licences |

   The plugins compile against Grey Hack's `Assembly-CSharp.dll`, `OSA.dll`, `Unity.TextMeshPro.dll` and
   `UnityEngine.UI.dll`, which `.github/scripts/download-game-assemblies.sh` decrypts from Spaces with the
   `GREY_HACK_ASSEMBLY_KEY` secret; `.github/scripts/upload-game-assemblies.sh` uploads them after a game update. The
   browser plugin's **browser-native** job builds the bridge per platform and adds the Ultralight SDK that
   `.github/scripts/download-ultralight.sh` pins.

4. **finish:** once approved (environment `github-release`), adds `SHA256SUMS` to each release, publishes the
   drafts and marks greyhack-message-hook's release as the latest (its `reman.toml` sets `latest = true`). A greybel
   release's archives then go to Spaces as `releases/greybel/<version>/`, with `releases/greybel/latest.json` naming
   the version and each target's archive, SHA-256 and size, which `greybel doctor` reads
   (`.github/scripts/upload-cli-release.sh`).
5. **marketplaces:** once approved (environment `marketplaces`), and after **finish** has uploaded greybel's release to
   Spaces, publishes the VSIX to the Visual Studio Marketplace and Open VSX.

A release stays a draft while any job fails. Re-run the failed jobs, or the workflow at the same commit: publish then
lists the apps tagged at that commit again (`is_new: false`) and the jobs rebuild them; attaching uses `--clobber`,
and the marketplaces skip a version they already have. Nothing is signed: Windows shows a SmartScreen warning and
macOS asks to allow the programs in System Settings.

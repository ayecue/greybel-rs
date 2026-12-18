# CI and releases

GitHub Actions runs reman tasks, deploys sites and the editor service, and releases apps. Workflows are in `.github/workflows`; `.github/actions/setup` installs the required toolchains, caches, packages, and the reman and typeport versions in `tools.toml`.

## CI (`ci.yml`)

Runs on pull requests, pushes to `main`, and manual dispatch.

| Job | Runs |
|---|---|
| `changes` | `reman check --base <base>` and `reman impact --since <base>` |
| `lint` | rustfmt, clippy, ESLint/Prettier, generated-file and history checks, and CSharpier through `reman lint` |
| `rust` | `reman test unit integration --language rust`, with `NEXTEST_FAILURE_OUTPUT=immediate-final` |
| `dotnet` | `reman test unit --language dotnet` |
| `typescript` | TypeScript builds and unit tests, the packaged extension, desktop and web VS Code tests under xvfb, and the `sites` build artifact |
| `deploy` | `deploy.yml` after the required jobs succeed |

For a pull request, `<base>` is its base commit. For a push, it is the commit of `main`'s last successful CI run, so changes from failed or cancelled runs are tested again. Pull requests and pushes run affected jobs and tasks; manual dispatch runs everything. Game tests are not part of CI.

To repeat a load-sensitive Rust test locally, use nextest options such as `cargo nextest run -p greybel-cli --stress-count 10` or add `-E 'test(name)'` for one test.

## Deploy (`deploy.yml`)

CI deploys affected sites and the service. **Actions → Deploy → Run workflow** can build and deploy selected targets without CI's tests.

- WebAssembly files for greybel-editor-web and greybel-api-reference-site go to `https://greybel-assets.fra1.digitaloceanspaces.com/wasm/<name>-<hash>.wasm`. `WASM_BASE_URL` points site builds there. `.github/scripts/upload-wasm.sh` uploads brotli-compressed files with long-lived cache headers and does not delete older files.
- The three sites deploy to Netlify without their `.wasm` files. Pushes to `main` deploy to production after approval in the `netlify` environment. Same-repository pull requests receive `pr-<number>` previews through `netlify-preview`, linked in a PR comment. Previews use the production editor service, whose `ALLOWED_ORIGINS` excludes them, so saving fails there.
- `greybel-editor-service` deploys after approval in `digitalocean` through `doctl apps create-deployment`. App Platform builds `main` according to `apps/rs/greybel-editor-service/deploy/app.yaml`; pull requests do not deploy it.

## Releases (`release.yml`)

Runs when a push to `main` changes `.changes/release.toml`, written by `reman release prepare` ([Development](development.md#releases)), or on manual dispatch.

1. **publish:** after `github-release` approval, `reman release publish --draft` tags unreleased app versions and creates draft releases from their changelogs.
2. **native:** builds `greybel`, `greybel-lsp`, and, for its release, `greyhack-setup` for each target. Linux uses `cargo zigbuild` with glibc 2.28 or musl. greybel-vs downloads the native toolchain instead of bundling it.
3. **App files:**

   | Release | Files |
   |---|---|
   | greybel-vs | `greybel-vs-<version>.vsix`, covering desktop platforms and VS Code for the Web |
   | greybel-cli | `greybel-<version>-<rust target>.tar.gz`, or `.zip` on Windows |
   | greybel-lsp-stdio | `greybel-lsp-<version>-<rust target>.tar.gz`, or `.zip` on Windows |
   | greyhack-setup-wizard | Platform archives containing `greyhack-setup`; a macOS app bundle; no window in musl builds |
   | greyhack-message-hook | `GreyHackMessageHook5.dll` for BepInEx 5 and `GreyHackMessageHook.dll` for BepInEx 6 |
   | greyhack-browser | Platform/BepInEx zip files containing the plugin, native renderer, Ultralight libraries, resources, and licences |

   Plugin builds use game assemblies that `.github/scripts/download-game-assemblies.sh` decrypts from Spaces with `GREY_HACK_ASSEMBLY_KEY`; after a game update, upload new ones with `.github/scripts/upload-game-assemblies.sh`. The browser-native job also downloads the pinned Ultralight SDK. The browser plugin is not part of the current release.

4. **finish:** after `github-release` approval, adds `SHA256SUMS`, publishes drafts, and marks greyhack-message-hook's release as latest (its `reman.toml` sets `latest = true`). It uploads greybel archives and `latest.json` to `releases/greybel/` on Spaces for toolchain downloads and doctor checks.
5. **marketplaces:** after `finish` uploads greybel and with `marketplaces` approval, `marketplaces.yml` publishes the release's VSIX to Visual Studio Marketplace and Open VSX. Run that workflow by hand with a `greybel-vs/v<version>` tag to publish a release again.

A release remains a draft if a job fails. Re-run failed jobs or the workflow at the same commit; uploads use `--clobber`, and marketplace publishing skips existing versions. Release programs are unsigned, so Windows SmartScreen and macOS Gatekeeper can warn or block them.

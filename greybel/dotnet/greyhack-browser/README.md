# greyhack-browser

BepInEx plugin that renders the pages of Grey Hack's in-game browser (banks, shops, jobs, ISPs and the pages of
players' web servers) with [Ultralight](https://ultralig.ht) instead of the game's PowerUI. The native side is
[`greyhack-browser-bridge`](../../rs/greyhack-browser-bridge/README.md), which also blocks every network request of a
page.

A page is converted before Ultralight shows it: HTML 4 markup (`<font>`, `<center>`, CSS written as attributes) is
rewritten, known broken game pages are replaced by repaired versions, PowerUI's default style sheet and zoom are added,
and image references point at the game's images. The page's buttons call the game as PowerUI's listeners did.

## Prerequisites

- .NET 10 SDK, and Grey Hack's assemblies from `GREY_HACK_PATH` (game folder) or `GREY_HACK_MANAGED_PATH` (its
  `Managed` folder).
- The Rust toolchain for the bridge, and for running it an Ultralight 2.0 SDK:
  `.github/scripts/download-ultralight.sh <windows-x64|linux-x64|macos-x64|macos-arm64> <folder>` extracts the pinned
  free SDK.

## Build and install

From `greybel/dotnet`:

```sh
make browser          # Release builds for BepInEx 5 and 6
make browser-debug
```

| Configuration | Assembly below `src/bin/` |
|---|---|
| `Release-BepInEx5`, `Debug-BepInEx5` | `<configuration>/BepInEx5/netstandard2.1/GreyHackBrowser5.dll` |
| `Release-BepInEx6`, `Debug-BepInEx6` | `<configuration>/BepInEx6/netstandard2.1/GreyHackBrowser.dll` |

A release contains one archive per platform and BepInEx major, to extract into the game folder:

```
BepInEx/plugins/GreyHackBrowser/
  GreyHackBrowser5.dll or GreyHackBrowser.dll
  HtmlAgilityPack.dll
  greyhack_browser_bridge.dll, libgreyhack_browser_bridge.so or .dylib
  Ultralight's libraries: UltralightCore, WebCore, Ultralight, AppCore
  resources/       icudt67l.dat, cacert.pem
  LICENSE          the plugin's licence
  ultralight-licenses/  Ultralight's licence, EULA and third-party notices
```

On macOS the archive's libraries are universal (Apple silicon and Intel) but not notarized: after extracting a
downloaded archive, run `xattr -dr com.apple.quarantine BepInEx/plugins/GreyHackBrowser` in the game folder so the
game may load them. The BepInEx setting `General.Enabled`
switches back to PowerUI. If Ultralight can't start, the plugin logs why and the game's renderer stays.

## Tests

```sh
ULTRALIGHT_SDK=/tmp/ultralight dotnet test --solution GreyHackBrowser.slnx
```

The tests call the bridge through the plugin's generated `NativeMethods.g.cs` and are skipped without
`ULTRALIGHT_SDK`. `dotnet test --project game-tests` applies the plugin's Harmony patches to the installed game's
assemblies.

## Ultralight's licence

The plugin uses the free edition of Ultralight under the Ultralight Free License Agreement, which among other terms
forbids modifying Ultralight or linking it statically. The agreement, its end-user licence agreement and Ultralight's
third-party notices are in each archive's `ultralight-licenses/` folder. Ultralight (c) Ultralight, Inc.

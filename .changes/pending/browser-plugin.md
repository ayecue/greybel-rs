---
dotnet/GreyHackBrowser: minor
rs/greyhack-browser-bridge: minor
---

- **Browser plugin:** the new BepInEx plugin `greyhack-browser` renders the pages of Grey Hack's in-game browser with Ultralight 2.0 instead of PowerUI, for BepInEx 5 and 6 on Windows, Linux and macOS. It converts the game's HTML 4 markup, repairs known broken pages, shows the game's images and passes the pages' buttons, text selection, scrolling, keyboard input and cursors to the game. If Ultralight can't start, the game's renderer remains.
- **Bridge:** `greyhack-browser-bridge` replaces the earlier C++ `ulbridge` with a Rust library that loads Ultralight at run time, renders on its own thread and gives C# frames in Unity's layout and a queue of events; `NativeMethods.g.cs` is generated with csbindgen.
- **Network requests:** pages can't reach the network. The free Ultralight edition ignores network-request callbacks, which the earlier bridge relied on, so every page gets a Content-Security-Policy that allows only local content, navigations off `file:`, `about:`, `data:` and `blob:` are stopped, the file system serves only Ultralight's resources and the game's images, and new windows and downloads are refused.

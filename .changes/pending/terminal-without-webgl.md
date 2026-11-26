---
duplex/terminal: minor
rs/greyhack-terminal-web: minor
ts/greyhack-terminal-web: minor
ts/greybel-vs: patch
ts/greybel-editor-web: patch
---

The terminal of VS Code and the web editor works without WebGL2, as in virtual machines, remote desktops and browsers that blocklist the graphics driver: the page puts the image the worker draws in software on a 2D canvas, drawn by `text-mesh-raster` like the MCP screenshots, instead of failing to open so that runs waited for the terminal until they timed out. Terminal protocol 1.1 adds `Paint`, the view for a viewport drawn as an RGBA `Image`. `TerminalPage.nextDraw` resolves with the `Scene` drawn with WebGL2 or the `Image` drawn in software, and `TerminalPage` throws `RenderError` only for a canvas with neither a WebGL2 nor a 2D context.

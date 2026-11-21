---
ts/greybel-vs: minor
rs/greybel-builder: minor
ts/greybel-builder: minor
duplex/builder: minor
rs/greyhack-setup: patch
---

VS Code has a Greybel view in the activity bar, the control center. It lists running builds, imports, runs and debug sessions with their progress and a Cancel button, and the latest 20 ended ones with their outcome, duration and failure. It shows Grey Hack's installation (game folder, BepInEx, message hook) and the running game, checked every 5 seconds while the view is visible, also when VS Code isn't focused: whether the message hook responds, the game's and hook's versions, and whether a single-player or online session is loaded. Its setup section, which **Greybel: Set up Grey Hack** opens instead of a quick pick, is laid out like greyhack-setup's window: the game's status, BepInEx (5, 6, a zip file or removal), the message hook (its release, a file or removal), the port and the duplicate Steam library, with a review before **Apply…**; a port change also sets `greybel.createIngame.port`. The view loads Preact from jsDelivr and looks like the rest of VS Code: collapsible panes with icon buttons in their headers, rows like tree items with codicons, and buttons, inputs and colors from the VS Code theme; the Greybel icon in the activity bar is the Greybel sloth. It also shows the simulated world the window's programs use, with Reset world, and buttons for building, importing, running, debugging, the API reference, the output preview, sharing, the profile and `greybel.json`.

The builder protocol 1.1 has `CheckGame`, which requests the running game's state from the message hook; checks run beside builds and imports, and repeated checks reuse one message hook connection until the hook stops responding.

`bepinex install --zip FILE` no longer requires `--bepinex`, and refuses both together.

The output preview names its source in the title, as in `Terminal (main.src)`, keeps the output of the last runs and debug sessions, and selects which one it shows from the title.

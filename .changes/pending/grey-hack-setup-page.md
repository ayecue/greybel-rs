---
ts/greybel-vs: minor
rs/greyhack-setup: patch
---

**Greybel: Set up Grey Hack** opens a setup page laid out like greyhack-setup's window instead of a quick pick: the game's status, BepInEx (5, 6, a zip file or removal), the message hook (its release, a file or removal), the port and the duplicate Steam library, with a review before **Apply…**. A port change also sets `greybel.createIngame.port`. The page loads Preact from jsDelivr.

`bepinex install --zip FILE` no longer requires `--bepinex`, and refuses both together.

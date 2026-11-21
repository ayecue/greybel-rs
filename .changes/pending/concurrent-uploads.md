---
rs/greyhack-message-hook-client: minor
rs/greybel-builder: patch
---

Builds and imports into Grey Hack send up to 32 files to the message hook before their responses arrive, instead of one response at a time; `Build::add_resources` sends a batch of files this way. Sending 250 files takes 10-15 ms instead of 30-90 ms; Grey Hack's saving of each file remains most of an import's time.

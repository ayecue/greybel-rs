---
rs/greyhack-message-hook-client: patch
---

Before closing its connection to Grey Hack, the client now sends the messages that are still waiting. Previously, a message sent right before the close could be lost.

---
rs/duplex-core: patch
rs/duplex-driver-stdio: none
---

A relay forwards a message larger than a batch again: an outbox splits a `Fragment` frame a relay forwards into fragments of the bytes it carries instead of wrapping it in fragments, which a channel can't join. The relay forwards each fragment as it arrives instead of buffering the complete message.

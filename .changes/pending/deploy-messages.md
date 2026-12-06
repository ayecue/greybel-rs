---
rs/greybel-deploy: minor
rs/greyhack-message-hook-client: minor
rs/greybel-builder: patch
rs/greybel-runtime: patch
---

- A run's asset upload that can't reach the message hook now reports `Grey Hack couldn't write the assets to {folder}: …` (as script failures already did) instead of `Grey Hack didn't receive the assets: …`, and a message hook that fails its health check is reported as `Grey Hack's message hook doesn't respond on port …` everywhere.

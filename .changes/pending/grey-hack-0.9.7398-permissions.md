---
rs/greyhack-behaviour: patch
rs/greyhack-world-core: patch
rs/greyhack-world: patch
---

The simulated world follows Grey Hack 0.9.7398's permissions: a system log created again is `-rwxr-xr-x` instead of `-rwxr-x---`, and creating `/var/system.log` or `/etc/passwd` again gives `/` and its folder `drwxr-xr-x`.

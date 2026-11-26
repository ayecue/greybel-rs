---
rs/greybel-bundler: major
rs/greybel-builder: patch
---

Builds and imports into Grey Hack no longer run a GreyScript in the game's terminal to create the folders first: the message hook creates missing folders as it creates the files, as it already did. An import of 20 files takes about 0.5 s instead of 1.5 s, one of 250 files about 3.8 s instead of 4.5 s. `Deployment` has no `pre_script` any more.

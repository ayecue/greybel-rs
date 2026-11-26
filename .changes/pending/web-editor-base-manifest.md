---
ts/greybel-editor-web: minor
---

The web editor starts a project's `greybel.json` from greybel-project's `BaseManifest`, as `greybel init` and greybel-vs do: its entry and the world's seed. A project without `greybel.json` uses the defaults of `greybel.json`, so builds and transformations use the `Default` mode instead of `Uglify` until `build.mode` says otherwise.

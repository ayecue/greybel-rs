---
rs/greybel-lsp: patch
---

Requests wait until the language server has read the files of the workspace.

The server requests the client's settings first. Before those arrive, requests were served from only the file they name, so references or a rename could miss every other file. In the web server, requests now also wait for the texts that the client sends. `shutdown` responds with an error to requests still queued.

Project discovery skips files that are not manifests. Previously it waited indefinitely for them when a client returned them.

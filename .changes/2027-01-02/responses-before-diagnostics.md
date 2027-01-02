---
rs/greybel-lsp: patch
---

The language server responds to a request before it computes diagnostics.

Responses previously waited until every program running an open file had its diagnostics analyzed. In a project where hundreds of test files import the same modules, this took minutes.

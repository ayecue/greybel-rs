---
rs/greybel-api-reference: minor
rs/greybel-mcp: patch
---

`greybel_api_reference::reference()`, `search()` and `render()` are replaced by `ApiReference::instance()` with `overview()`, `sections()`, `search()` and `render()`. The reference builds its type list, link table and sections once per process instead of on every request.

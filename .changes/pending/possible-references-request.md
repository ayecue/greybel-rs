---
rs/greybel-lsp: minor
---

Language server clients can request possible references separately from `textDocument/references`.

The request `custom/possible-references` lists the uses of a member's name on receivers of unknown type, and the names passed as a string with their map. `textDocument/references` omits them for clients with the experimental capability `possibleReferences`; for other clients it still includes them.

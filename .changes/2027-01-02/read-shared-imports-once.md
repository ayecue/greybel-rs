---
rs/greybel-documents-host-provider: patch
---

Building and running programs no longer read a file again for each import of it.

To resolve an import, a build or run requests the file's content from the client. Previously the provider did not record that the file existed after reading it, so each further import requested and read the file again.

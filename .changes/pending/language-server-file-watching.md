---
rs/greybel-documents: minor
rs/greybel-documents-fs-provider: patch
rs/greybel-lsp: patch
ts/greybel-vs: patch
rs/greybel-builder-stdio: none
rs/greybel-documents-host-provider: none
rs/greybel-documents-memory-provider: none
rs/greybel-interpreter: none
rs/greybel-ms-intrinsics: none
rs/greybel-transpiler: none
---

The language server no longer searches the whole workspace when a file is created. A created file of the file pattern outside excluded folders is added and read on its own; anything else is ignored. Before, every created file, such as a build writing thousands of files to `target/`, started a full search, so the server could stay busy for hours in large workspaces. Any other created path outside excluded folders is searched as a folder, so the scripts of a folder moved into the workspace are read too, and a deleted folder removes the files below it. The server registers its watchers with clients that support dynamic registration: changes of files of its file pattern (`**/*.{src,gs,ms}` by default) and the creation and deletion of every path; VS Code no longer reports changes to every file. Workspace searches read the entry type from the folder listing instead of checking each entry again, about five times faster. `greybel_documents::FilePattern` matches include and exclude globs for the search and for created files.

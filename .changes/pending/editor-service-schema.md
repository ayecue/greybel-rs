---
rs/greybel-editor-service: minor
ts/greybel-editor-service-client: minor
ts/greybel-editor-web: patch
ts/greybel-vs: patch
---

greybel-editor-service's request and response bodies and the web editor's project document are declared in the typedef schema `schemas/editor-service/1.0.schema`. The service's Rust types and the new TypeScript package `greybel-editor-service-client` are generated from it, so the service, the web editor and greybel-vs check workspaces by the same requirements: 1 to 500 files, paths relative with `/`, without empty, `.` or `..` folders, and at most 255 bytes long. The service also checks that the entry is one of the files and that they have at most 1,200,000 characters.

`greybel-editor-service-client` has `EditorService` (`saveWorkspace`, `findWorkspace`, with the service's message as `EditorServiceError`) and `ProjectDocumentText`, which the web editor stores and links projects of several files with. The web editor reads the first entry of a folder's `greybel.json` with greybel-project.

A request body that isn't a workspace now gets status `400` with the path, line and column of the first wrong value, also for a missing field (it was `422`), and a project document posted to `/code` is checked like a workspace. Project documents are written with `entry` and `files` before `greybel` and `version`. The Docker image is built from the repository root (`docker build -f apps/rs/greybel-editor-service/Dockerfile .`), and the App Platform spec's `source_dir` is `/`.

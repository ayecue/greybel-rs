---
ts/greybel-vs: minor
dotnet/GreyHackMessageHook: patch
---

In VS Code, starting a build or import while one runs cancels the running one and starts once it has stopped; the replaced one shows no message. Builds and imports are recorded with their outcome, and the latest 20 per workspace are listed. The message hook runs one build at a time, so a build that replaces a stopped one opens its windows after the stopped one closed its own.

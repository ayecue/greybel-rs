---
rs/duplex-core: minor
ts/duplex-core: minor
---

A client whose version the provider refuses learns the provider's version: `ConnectionFailure::version_refusal()` (`versionRefusal` in TypeScript) gives the provider's version, the client's, the majors the provider accepts and which side is older, and reads as "The provider is at version 1.0 which does not satisfy the client requirement of 2.x. Please update the provider." (or "… update the client."). The `Refuse` frame already carried these versions; clients used to drop them.

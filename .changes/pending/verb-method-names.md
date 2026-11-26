---
rs/duplex-tokio: major
ts/duplex-core: major
ts/duplex-driver-stdio: major
ts/duplex-driver-http: patch
ts/duplex-driver-websocket: patch
ts/duplex-driver-worker: patch
dotnet/DuplexCore: major
rs/duplex-core: major
---

Methods and functions that are not getters start with a verb, in Rust as well as TypeScript and C#.

- duplex-core's `BinaryWriter` and `BinaryReader`, now typecast-binary's: `BinaryWriter` writes with `write_u8`, `write_string`, `write_bytes`, `write_varuint`, … and `BinaryReader` reads with `read_u8`, `read_string`, `read_bytes`, `read_varuint`, …; TypeScript `writeU8`/`readU8` and so on, matching the C# `WriteU8`/`ReadU8`. TypeScript `asBytes` is `getBytes`. The readers' `finish` is `verify_end` (Rust), `verifyEnd` (TypeScript) and `VerifyEnd` (C#).
- duplex-core's `FieldAccess::field`, now typedef-core's, is `find_field`.
- duplex-core: `Dispatch::message`/`notification` are `dispatch_message`/`dispatch_notification`; TypeScript `Transport.of` is `Transport.resolve`, `ChannelError.message` is `ChannelError.describe`, `Driver.now`/`random` are `getTime`/`createRandomBytes`, `StreamDriver.stdio`/`child`/`tcp` are `fromStdio`/`fromChild`/`fromTcp`. C# `VersionNumber.WithLowerMinor` is `SelectLowerMinor` and `HealthCheck.With` is `ApplyOverrides`.
- duplex-tokio: `random_bytes` is `generate_random_bytes`.

---
rs/typedef-schema: minor
rs/duplex-protocol: major
rs/duplex-macros: major
rs/duplex-ts: minor
rs/duplex-cs: minor
rs/duplex-driver-http: none
rs/duplex-driver-websocket: none
rs/typedef-rs: minor
rs/typedef-ts: minor
rs/typedef-cs: minor
rs/typedef-core: minor
rs/duplex-core: major
rs/typedef-test-support: patch
dotnet/TypedefCore: minor
ts/typedef-core: minor
ts/duplex-core: major
dotnet/DuplexCore: major
ts/duplex-driver-http: none
ts/duplex-driver-stdio: none
ts/duplex-driver-websocket: none
ts/duplex-driver-worker: none
ts/greyhack-terminal-text: patch
ts/greyhack-terminal-web: patch
ts/greyhack-world-operations: patch
duplex/core: none
duplex/api-reference: none
duplex/greyhack-test-support: none
duplex/language-server: none
duplex/terminal: none
duplex/terminal-text: none
duplex/workbench: none
duplex/world: none
duplex/world-host: none
ts/typecast-binary: minor
dotnet/TypecastBinary: minor
rs/typecast-rs: minor
rs/typecast-ts: minor
rs/typecast-cs: minor
ts/typecast-json: minor
dotnet/TypecastJson: minor
rs/typedef-macros: minor
rs/typecast-macros: minor
rs/greybel-project: patch
---

New: the `typedef/` workspace (Rust, TypeScript and .NET) contains the type language of duplex on its own, with a runtime and a declaration generator per language. Duplex builds its protocols, routers and migrations on it, and typecast (see its note) the binary and JSON codecs.

**Schema language.** The new `typedef-schema` crate in the new `typedef/` workspace contains duplex's type language on its own: `Schema::parse` reads a `.schema` file of structs, unions, enumerations, constants and tags, and `SchemaParser` and `SchemaCheck` let a language built on it parse and check its own items. duplex definitions are that language plus a protocol: `Definition::schema()` returns their `Schema`, which replaces `Definition::types`, `declaration`, `constants`, `constant`, `tags`, `tag_declaration`, `tag_value`, `value_of`, `default_of` and `bounds_of`; the last four are now `resolve_tag_value`, `resolve_value`, `resolve_default` and `resolve_bounds`. `SchemaParser`'s methods start with the verb of what they do (`parse_name`, `parse_tags`, `parse_type_ref`, `advance`, `create_token_error`, …). `Name`, which writes a declared name in PascalCase, camelCase or snake_case, moved there too, with `of_pascal`, `of_snake`, `with_prefix`, `with_suffix` and `extend_pascal` now public, and `pascal`, `camel` and `snake` renamed `to_pascal`, `to_camel` and `to_snake`; `Symbol` stays in duplex-protocol, its `pascal` renamed `to_pascal`. duplex's `Encoding`, a type reference with its declared types resolved, is now `typedef_schema::TypeShape`, returned by `Schema::resolve_shape`, and `RequirementTable` records which declared types need validation and the patterns of their strings; duplex's `Plan::requirement_types`, `requires` and `patterns` became `Plan::requirements`. The type model (`TypeRef`, `Field`, `Value`, `TagPlace`, `PatternTable`, `DefinitionError` and the other model types) moved from `duplex_protocol` to `typedef_schema`; `TagPlace::Protocol` and `TagPlace::Message` became `TagPlace::Extension(Protocol::TAG_PLACE)` and `TagPlace::Extension(Message::TAG_PLACE)`. Definitions and their fingerprints are unchanged.

The lexer is generated with `logos`, and the parser stays hand-written. Every error message of definitions and `.schema` files is a full sentence that says what is wrong and how to fix it, for example `invalid pattern `(a`: it is not a valid regular expression` instead of `the pattern `(a` isn't a pattern a table can match`, and `the union `U` needs at least one variant` instead of `the union `U` has variants`.

**Rust declarations.** The new `typedef-rs` generates the Rust declarations of typedef types as tokens: `RustDeclarationBuilder` declares a schema's constants and types with their derives, `Default`, `Validatable` and tag metadata, `RustTypeMapper` maps type references to owned Rust types and values, `RustValidation` writes the pattern tables and `Validation`s, `RustMetadata` the tag tables and their `Metadata`, `FieldAccess` and `AsValueRef` implementations, and `RustIdent` and `RustDocumentation` turn names and doc comments into identifiers and `#[doc]` attributes. A codec adds its trait implementations to each type by implementing `RustCodec`, and a language built on typedef declares its own structs with `StructItem` and a `FieldTypeMapper` for their fields. duplex-macros now declares types and messages through typedef-rs and adds its protocol code, with the binary codec from typecast-rs; the declarations it generates are unchanged apart from the name of the pattern tables, `__TYPEDEF_PATTERN_N`.

typedef-schema adds `Member::resolve_values`, an enumeration's member values with positions where none is given.

**TypeScript declarations.** The new `typedef-ts` generates the TypeScript declarations of typedef types: `TsDeclarationBuilder` declares a schema's constants, a class for each struct, an abstract class with a class for each variant for each union, and an enum with a namespace for each enumeration; `TsFieldMemberBuilder` writes the `Fields` and `Init` interfaces, the constructor that applies defaults and the getters of a class of fields; `TsMetadata` the tag tables; `TsTypeMapper` the TypeScript types and values; and `Ts` is the oxc AST builder they share. A codec adds its members to each declaration by implementing `TsCodec`. duplex-ts now declares types and message fields through typedef-ts and adds its protocol code, with the binary codec from typecast-ts; the generated declarations are unchanged.

typedef-schema adds `Schema::flatten_fields`, a field list with each flattened field replaced by the fields of its struct.

**C# declarations.** The new `typedef-cs` generates the C# declarations of typedef types: `CsDeclarationBuilder` writes a schema's `Constants` class, a sealed class for each struct, an abstract class with a sealed class for each variant for each union, and an enum with a static class of its `EnumType` for each enumeration; `CsProperty` is a field's property and constructor parameter, `CsMetadata` writes the `typedef-core` tag, field and type metadata, and `CsCode` is the indented source it writes to. A codec adds its members to each declaration by implementing `CsCodec`. duplex-cs now declares types and message properties through typedef-cs and adds its protocol code, with the binary codec from typecast-cs; the generated declarations are unchanged.

**Record keys.** `record<K, V>` takes the type of its keys: `string`, with its length and pattern, or an enumeration. `record<V>` stays the shorthand for `record<string, V>`, so existing definitions, their fingerprints and generated code don't change. Enumeration keys are encoded as their member values, and keys with requirements are validated like values.

- Rust: `BTreeMap<K, V>`; generated enums also derive `PartialOrd` and `Ord` and implement `typedef_core::RecordKey`, which tag values use for entry names. `Validation::Entries` checks the keys and values of a record.
- TypeScript: `Record<string, V>` for string keys, `ReadonlyMap<K, V>` for enumeration keys.
- C#: `IReadOnlyDictionary<K, V>`.

**List and record defaults.** Field defaults can be lists and records: `extensions: list<string> = ["src", "gs"]`, `levels: record<Level, u8> = { Error: 2 }`, `variables: record<string> = {}`. Their items, keys and values are checked against the field's type and requirements, and a record can't name a key twice. Rust defaults to a `Vec` and a `BTreeMap`, TypeScript to an array, an object or a `Map`, and C# to an array or a `Dictionary`; a C# constructor takes such a field as a nullable parameter, or an `Optional` for a nullable field, since C# parameter defaults must be constants.

Every typedef generator now writes the declarations of `typedef/fixtures/declarations.schema` into its language's typedef-core tests, which compile them and check their defaults, validation and tags: `UPDATE_RS`, `UPDATE_TS` and `UPDATE_CS` rewrite them, and `cargo reman generate` runs the `rs::` tests too. The C# generator names an enumeration member through a cast when a property of the class hides the enumeration's name, and Rust string constants are `&str`.

**Struct inheritance.** `struct B extends A { … }` declares a struct with the fields of `A` first, then its own. `A` must be a declared struct, a struct can't extend itself, directly or through another struct, and its fields' names must differ from those it extends. `Schema::resolve_struct_fields` and `resolve_struct_properties` list a struct's fields with those it extends, `Schema::parent` and `is_extended` relate the structs.

- Rust: one struct with every field, its `Default`, validation and tags covering them all.
- TypeScript: `class B extends A`, whose `Fields` and `Init` interfaces extend those of `A`; its constructor passes its argument to `A`'s and adds the defaults of its own fields, and it has getters for its own fields only.
- C#: `class B : A`, whose constructor takes every field and passes those of `A` to its base; `A` is no longer `sealed`, and duplex's `Write` is `virtual` in `A` and `override` in `B`.
- duplex encodes the fields of `A` before those of `B` in one layout, the fingerprint names the struct a struct extends, and a minor version can't change it.

**Overlays.** `use typedef 1.0;` declares typedef's generator tags, of which `@overlay` is the first. A field tagged `@overlay` has the overlay of its struct as its type: `SettingsOverlay` for `Settings`, declared after the schema's types for that struct and the structs of its struct fields. Every field of an overlay is optional and has no default; a struct field has the overlay of its struct as its type. `Schema::resolve_overlaid_structs`, `overlay`, `resolve_overlay_change` and `TypeDeclaration::overlay` relate overlays to their structs.

The generated `apply(original)` (`Apply` in C#) returns `original` with the overlay's changes: a field present replaces the original's value, the entries of a record replace those of the same keys and add the others, an overlay of a struct changes the struct, or its defaults when the original has none, and `null` clears a nullable struct. The schema check rejects an `@overlay` field whose type isn't a struct, a declared type named like an overlay, a struct field both optional and nullable, and one an overlay can't build from defaults.

typedef-core for .NET adds `RecordMerge.Apply`. Rust structs whose every field defaults to `None` derive `Default`.

**Runtimes.** The new `typedef-core` runtimes, in Rust, TypeScript and C#, contain what code generated from typedef types uses apart from its codec, so generated declarations no longer depend on duplex's runtime:

- Rust: the tag tables (`Tag`, `TagValue`, `Metadata`, `FieldTagContainer`, `FieldAccess`, `ValueRef`, `AsValueRef`), the values `Bytes`, `Fixed32` and `Fixed64`, and validation (`Validation`, `Validatable`, `Pattern`). `Validatable::validate` returns the new `ValidationError { path, requirement }`, which duplex's `Error` converts from; `ValidationError::prepend_position` prepends a field position as `Error::invalid_field` does. `Validation`'s checks are `verify_length`, `verify_max_length` and `verify_pattern`. `ValidatedEncode` and `ValidatedDecode` are typecast-core's (see the typecast note).
- TypeScript: `Tag` (with `Tag.find` and `Tag.findAll`), `TagValue`, `FieldTagContainer` (with `FieldTagContainer.findByTag`), `MemberTagContainer`, `BODY` and `Pattern`.
- C#: `Tag`, `FieldType`, `StructType`, `UnionType`, `VariantType`, `EnumType` and `MemberType` in `Typedef.Core.Tags`, `Pattern`, `Requirement` and `ValidationException` in `Typedef.Core.Validation`, `Optional<T>` in `Typedef.Core.Values` and `RecordMerge` in `Typedef.Core.Overlays`.

Finding a field by tag is `FieldTagContainer::find_by_tag`, `FieldTagContainer.findByTag` and `FieldType.FindByTag`, which were `with_tag`, `fieldWithTag` and `FindWithTag` in duplex-core, and the pattern tables' `accepting` is `acceptance`. duplex-core no longer exports these, and the code duplex-macros, duplex-ts and duplex-cs generate takes them from typedef-core, so a crate or package with generated bindings depends on typedef-core too. Unity plugins compile `typedef/dotnet/typedef-core/src` into themselves beside duplex-core's sources. duplex-ts's `Module::with_core_types` and `with_core_message`, which only duplex-core's own definition used, are removed.

**Versions.** Versioning of definitions moved from duplex-protocol into typedef-schema, so `.schema` folders (`<major>.<minor>.schema` plus `fingerprints.json`) are versioned the same way as protocols.

- `Version`, `VersionHistory`, `MinorVersionTable`, `DefinitionVersion`, `FingerprintTable`, `FolderFailure` and `VersionsError` are exported by typedef-schema and are generic over `VersionedDefinition`, implemented by `Schema` and duplex's `Definition`: `VersionHistory<Definition>::load(folder)`.
- typedef-schema's `TypeComparison` checks a minor's types against the previous minor and returns the `AdditionTable` of fields, variants and members; duplex's `ProtocolComparison` adds the core, channel, handshake and messages on top, recorded in `ProtocolAdditionTable` (`types()` returns the typedef additions).
- `TypeFingerprint` writes the layout fingerprint of types; duplex's protocol fingerprint uses it, so every recorded layout fingerprint is unchanged.
- A minor may no longer rename a type, field, variant or member, since the JSON codec writes them by name; messages may still be renamed.
- `fingerprints.json` records `{ "layout": N, "names": N }` per version; changing the names of a released version fails like changing its layout. `MinorVersionTable::status(minor)` became `get(minor)`, and `Definition::fingerprint_of` was removed in favour of `TypeFingerprint::of_type`.

**Imports.** `.schema` and `.protocol` files import schema versions with `use name M.m;` or `use name M.m as alias;`.

- `SchemaLibrary::new(roots)` resolves imports from `<root>/<name>/<M.m>.schema` and loads folders (`load`, `release`, `read_sources`); `Schema::parse_in` and `Definition::parse_in` parse with a library. `Schema::parse` and `Definition::parse` reject imports.
- Imported types and constants record their `TypeOrigin`. An alias declares them as `alias.Name`; a name declared twice is an error unless both come from the same schema version.
- A minor may import a newer minor of the same schema major only. Additions of imported types count from the importing definition's versions, so a type moved into a schema retains its fingerprints.
- Generators declare only what a schema declares itself and reference imported types and constants in the code of their own schema, with that schema's codecs: `include_schema!` of typedef-macros and typecast-macros takes `imports = { name = path }` (`ImportModuleTable`), resolves imports next to its folder and rebuilds when an imported file changes; TypeScript takes `TsImportTable` (named imports, or `import * as alias` for an alias), C# `CsNamespaceTable` (`using`, or `using Alias = …;` with `Alias.Name`). A protocol that imports a schema fails to generate instead (`Definition::has_imported_types`).
- TypeScript JSON: a `flatten` field reads and writes the fields of its struct as properties of the containing class, as the generated class declares them; it read them into a nested value the class ignored before.
- `use typedef` reports a wrong version as "`use typedef` takes version 1.0".

**Migrations.** Conversions of values between majors move from duplex into typedef, and items pair up by name or a new `renames` instead of by position.

- typedef-schema: types, fields, variants and members may name the previous major's item they convert from and to with `renames` (`struct Daemon renames World`, `port: u16 renames world_port = 41741`, `Journal renames Log`). A `renames` must not name the item itself, an item a sibling declares or another sibling renames, and a minor can't change it. `TypeMigration` pairs two majors' schemas: `find_counterpart`, `pair_fields`, `is_convertible`, `is_automatic`, `resolve_conversions` and `is_identical`; `Direction` and `Rewrite` (whose `by_default` became `automatic`) moved here from duplex-protocol, and the names fingerprint includes renames.
- typedef-core: `MigrationError`, the error of a conversion the other major has no representation for.
- typedef-rs: `RustMigrationBuilder` generates a trait method `up_x`/`down_x` per declared type, with a body when every field, variant and member pairs up and without one when the conversion is written by hand.
- typedef-ts: `TsMigrationBuilder` generates the same as methods `upX`/`downX` of an abstract class.
- duplex-protocol: `MigrationPlan` uses typedef's `TypeMigration`; `MigrationError` became `MigrationPlanError` with a `Renames` case. Messages convert automatically when their fields pair up by name, so reordered fields no longer need a hand-written method.
- duplex-macros and duplex-ts: generated migrations call the type methods on the migration itself (`self.down_phase(…)`, `this.downPhase(…)`) instead of static conversions, so a hand-written type conversion is a method to implement; duplex-core converts `MigrationError` into `ErrorCode::UnsupportedVersion`.

**Kebab case.** `use typedef 1.0;` declares `@kebab_case` for enumerations and unions, whose members and variants JSON then writes in kebab-case (`NumberLiterals` as `number-literals`), also as record keys; `TypeDeclaration::to_item_text` returns that text. `@overlay` may tag a struct to declare its overlay without a field. TypeScript enumerations tagged `@kebab_case` get `jsonTexts`, which `JsonEnumerationCodec` reads; C# `JsonEnumeration` takes `texts`. Binary encoding and fingerprints don't change. `@json_name("$schema")` gives a field a JSON key other than its name in camelCase; two fields of a struct can't have the same key. On a member or variant, `@json_name("In-Game")` is its JSON text, also as a record key, before `@kebab_case` and `@lower_case`. `@lower_case` writes members and variants in lowercase (`GreyScript` as `greyscript`); `TypeDeclaration::has_item_case` tells whether any of these tags applies. A `flatten` field of a struct with an overlay stays required in the overlay, as the overlay of its struct, and `apply` applies it; a struct whose `flatten` fields' structs all have defaults has `Default` in Rust, and TypeScript classes get a getter creating the struct of each `flatten` field. Imported structs keep their overlays in their schema.

Generated Rust enumerations implement `FromStr` for their members' texts, failing with typedef-core's new `MemberTextError`.

**Struct defaults.** A struct field can default to `{}`, the struct with the default of each of its fields (`build: BuildSettings = {}`), when every field of the struct is optional or has a default. `Value::StructDefaults` is that value; Rust writes it as `Default::default()`, TypeScript as `new BuildSettings({})` and C# as `new BuildSettings()`.

**TypeScript metadata.** Generated TypeScript classes and enumerations carry their doc comments as metadata: a static `docs` of a struct, union or variant class, a `docs` constant of an enumeration's namespace, and `docs` on each `FieldTagContainer` and `MemberTagContainer`, present when the schema documents the item. Each `FieldTagContainer` also has the field's `type`, a `ValueType` naming its kind and, through a thunk, the struct, union or enumeration it is declared as, so code can walk from a class's fields into the types they contain. typedef-core exports `ValueType`, `TypeMetadata`, `StructMetadata` and `EnumerationMetadata`; duplex-core's `Message` declares `docs`. typecast-json's `JsonEnumerationCodec.getMemberText` returns the string an enumeration member is written as.

**Macros.** New macros declare the Rust types of one major of a `.schema` folder in place, instead of a build script: typedef-macros' `include_schema!("$SCHEMAS/greybel", major = 1)` the declarations, typecast-macros' `include_schema!(…, major = 1, codecs = [binary, json])` the declarations with the named codecs. The folder is relative to `CARGO_MANIFEST_DIR` or to the environment variable a leading `$NAME/` names; the newest minor of the major is declared, and Cargo builds the crate again when a file of the folder changes. typedef-rs' `DefinitionFolder` and `FolderHistory` read such a folder for macros; duplex-macros reads its protocol folders with them. greybel-project declares its types with typecast-macros and no longer has a build script. typedef-schema's tests check the versions and fingerprints of every folder below `schemas/` and of the versioned fixtures, recorded with `RELEASE_VERSIONS=1`, and the fixture `typedef/fixtures/migration` records its released majors.

**Checks.** A constant default is checked against the requirements of the field it defaults, and list and record defaults write their items with their lengths into the canonical text, so different defaults don't share a fingerprint. Structs without fields derive `Default` in Rust, and the names `self`, `Self`, `crate` and `super` become `self_`, `Self_`, `crate_` and `super_` there. Imported tags must agree on whether they repeat. TypeScript doc comments write `*/` as `*\/`, and TypeScript migrations convert the properties of flattened fields.

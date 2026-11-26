mod imports;
mod protocol;

use std::fmt::{self, Display, Formatter};

use duplex_protocol::{Definition, MigrationPlan, Plan, Role, Status};
use oxc_allocator::Allocator;
use typecast_ts::{BinaryCodec, BinaryStatementBuilder};
use typedef_schema::MinorVersionTable;
use typedef_ts::{Ts, TsDeclarationBuilder};

use crate::declaration::{MigrationClass, RoleDeclarationBuilder};

const CORE: &str = "duplex-core";
const GENERATOR: &str = env!("CARGO_PKG_NAME");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    Types,
    Protocol,
    Role(Role),
    Migration,
}

#[derive(Clone, Copy)]
struct Migration<'a> {
    older: MinorVersionTable<'a, Definition>,
    older_module: &'a str,
    newer_module: &'a str,
}

/// TypeScript module for one definition major version.
pub struct Module<'a> {
    major: MinorVersionTable<'a, Definition>,
    content: Content,
    core: &'a str,
    types: Option<&'a str>,
    protocol: Option<&'a str>,
    migration: Option<Migration<'a>>,
}

impl<'a> Module<'a> {
    /// Returns a module declaring major-version types and binary codecs.
    #[must_use]
    pub fn generate_types(major: MinorVersionTable<'a, Definition>) -> Self {
        Self::new(major, Content::Types)
    }

    /// Returns a module declaring major-version types, protocol, messages, and peers.
    ///
    /// # Panics
    ///
    /// Panics if the major lacks a supported protocol.
    #[must_use]
    pub fn generate_protocol(major: MinorVersionTable<'a, Definition>) -> Self {
        Self::with_protocol_types(major, Content::Protocol)
    }

    /// Returns a module declaring the channel and router for `role`.
    ///
    /// # Panics
    ///
    /// Panics if the major lacks a supported protocol.
    #[must_use]
    pub fn generate_role(major: MinorVersionTable<'a, Definition>, role: Role) -> Self {
        Self::with_protocol_types(major, Content::Role(role))
    }

    fn with_protocol_types(major: MinorVersionTable<'a, Definition>, content: Content) -> Self {
        let latest = major.latest();

        assert!(
            latest.definition.protocol().is_some(),
            "{} declares a protocol",
            latest.version
        );
        assert!(
            *latest.definition.status() != Status::Unavailable,
            "{} is supported",
            latest.version
        );
        assert!(
            !latest.definition.has_imported_types(),
            "{} imports a schema; the generators don't generate the imports of protocols yet",
            latest.version
        );

        Self::new(major, content)
    }

    /// Returns a module converting messages between consecutive protocol majors.
    ///
    /// # Panics
    ///
    /// Panics if the majors are nonconsecutive or cannot migrate.
    #[must_use]
    pub fn generate_migration(
        older: MinorVersionTable<'a, Definition>,
        newer: MinorVersionTable<'a, Definition>,
        older_module: &'a str,
        newer_module: &'a str,
    ) -> Self {
        assert_eq!(
            older.major() + 1,
            newer.major(),
            "the majors are consecutive"
        );
        if let Err(error) = MigrationPlan::of(&Plan::of(older), &Plan::of(newer)) {
            panic!("{error}");
        }

        Self {
            migration: Some(Migration {
                older,
                older_module,
                newer_module,
            }),
            ..Self::with_protocol_types(newer, Content::Migration)
        }
    }

    fn new(major: MinorVersionTable<'a, Definition>, content: Content) -> Self {
        Self {
            major,
            content,
            core: CORE,
            types: None,
            protocol: None,
            migration: None,
        }
    }

    /// Sets the `duplex-core` import path.
    #[must_use]
    pub fn with_core(mut self, core: &'a str) -> Self {
        self.core = core;

        self
    }

    /// Imports and re-exports the protocol from `protocol` rather than declaring it.
    #[must_use]
    pub fn with_protocol(mut self, protocol: &'a str) -> Self {
        self.protocol = Some(protocol);

        self
    }

    fn declares_protocol(&self) -> bool {
        match self.content {
            Content::Types | Content::Migration => false,
            Content::Protocol => true,
            Content::Role(_) => self.protocol.is_none(),
        }
    }

    fn declares_types(&self) -> bool {
        match self.content {
            Content::Types => true,
            Content::Migration => false,
            Content::Protocol | Content::Role(_) => {
                self.declares_protocol() && self.types.is_none()
            }
        }
    }

    fn plan(&self) -> Plan<'a> {
        Plan::of(self.major)
    }

    fn header(&self) -> String {
        let latest = self.major.latest();
        let source = match (self.content, latest.definition.protocol()) {
            (Content::Protocol, Some(protocol)) => {
                format!("the protocol `{}` {}", protocol.name, latest.version)
            }
            (Content::Role(role), Some(protocol)) => {
                format!(
                    "the protocol `{}` {} for its {}",
                    protocol.name,
                    latest.version,
                    role.keyword()
                )
            }
            (Content::Migration, Some(protocol)) => format!(
                "the protocol `{}`, migrating {}.x up to {}.x",
                protocol.name,
                latest.version.major - 1,
                latest.version.major
            ),
            _ => format!("the types of a definition {}", latest.version),
        };

        ["Generated by", GENERATOR, "from", &source].join(" ") + "; do not edit."
    }
}

impl Display for Module<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let plan = self.plan();
        let allocator = Allocator::default();
        let ts = Ts::new(&allocator);
        let codec = BinaryStatementBuilder::new(&ts, &plan.layout);

        ts.add_header(&self.header());

        let mut body = self.generate_imports(&ts, &plan);

        if self.declares_types() || self.declares_protocol() {
            body.extend(codec.requirements().patterns());
        }

        if self.declares_types() {
            let binary = BinaryCodec::new(&codec);

            body.extend(
                TsDeclarationBuilder::new(codec.types(), plan.definition.schema())
                    .with_codec(&binary)
                    .generate_declarations(),
            );
        }

        if let Some(migration) = self.migration {
            let older = Plan::of(migration.older);
            let migration = MigrationPlan::of(&older, &plan)
                .expect("`Module::migration` checked the majors can be migrated between");

            body.push(MigrationClass::new(&ts, &migration).declaration());
        }

        if let Some(protocol) = plan.protocol.as_ref().filter(|_| self.migration.is_none()) {
            if self.declares_protocol() {
                body.extend(Self::generate_protocol_declarations(&ts, &codec, protocol));
            }

            if let Content::Role(role) = self.content {
                body.extend(
                    RoleDeclarationBuilder::new(&ts, protocol.select_role(role)).declarations(),
                );
            }
        }

        f.write_str(&ts.print(body))
    }
}

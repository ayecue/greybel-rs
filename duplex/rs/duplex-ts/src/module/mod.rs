mod imports;
mod protocol;

use std::fmt::{self, Display, Formatter};

use duplex_protocol::{Definition, MigrationPlan, Plan, Role, Status};
use oxc_allocator::Allocator;
use typecast_binary_layout_ts::{BinaryCodec, BinaryStatementBuilder};
use typecast_binary_ts::Binary;
use typedef_schema::MinorVersionTable;
use typedef_ts::{Ts, TsDeclarationBuilder, TsImportTable};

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
    older_versions: MinorVersionTable<'a, Definition>,
    older_module: &'a str,
    newer_module: &'a str,
}

pub struct Module<'a> {
    major: MinorVersionTable<'a, Definition>,
    content: Content,
    core: &'a str,
    types: Option<&'a str>,
    protocol: Option<&'a str>,
    migration: Option<Migration<'a>>,
    imports: Option<&'a TsImportTable>,
}

impl<'a> Module<'a> {
    #[must_use]
    pub fn generate_types(major: MinorVersionTable<'a, Definition>) -> Self {
        Self::new(major, Content::Types)
    }

    #[must_use]
    pub fn generate_protocol(major: MinorVersionTable<'a, Definition>) -> Self {
        Self::with_protocol_types(major, Content::Protocol)
    }

    #[must_use]
    pub fn generate_role(major: MinorVersionTable<'a, Definition>, role: Role) -> Self {
        Self::with_protocol_types(major, Content::Role(role))
    }

    fn with_protocol_types(major: MinorVersionTable<'a, Definition>, content: Content) -> Self {
        let latest_minor = major.latest();

        assert!(
            latest_minor.definition.protocol().is_some(),
            "{} declares a protocol",
            latest_minor.version
        );
        assert!(
            *latest_minor.definition.status() != Status::Unavailable,
            "{} is supported",
            latest_minor.version
        );
        if let Err(error) = Plan::new(major).verify_import_minors() {
            panic!("{}: {error}", latest_minor.version);
        }

        Self::new(major, content)
    }

    #[must_use]
    pub fn generate_migration(
        older_versions: MinorVersionTable<'a, Definition>,
        newer_versions: MinorVersionTable<'a, Definition>,
        older_module: &'a str,
        newer_module: &'a str,
    ) -> Self {
        assert_eq!(
            older_versions.major() + 1,
            newer_versions.major(),
            "the majors are consecutive"
        );
        if let Err(error) = MigrationPlan::new(
            &Plan::new(older_versions),
            &Plan::new(newer_versions),
            newer_versions.migration(),
        ) {
            panic!("{error}");
        }

        Self {
            migration: Some(Migration {
                older_versions,
                older_module,
                newer_module,
            }),
            ..Self::with_protocol_types(newer_versions, Content::Migration)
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
            imports: None,
        }
    }

    #[must_use]
    pub fn with_imports(mut self, imports: &'a TsImportTable) -> Self {
        self.imports = Some(imports);

        self
    }

    #[must_use]
    pub fn with_core(mut self, core: &'a str) -> Self {
        self.core = core;

        self
    }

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
        Plan::new(self.major)
    }

    fn header(&self) -> String {
        let latest_minor = self.major.latest();
        let source = match (self.content, latest_minor.definition.protocol()) {
            (Content::Protocol, Some(protocol)) => {
                format!("the protocol `{}` {}", protocol.name, latest_minor.version)
            }
            (Content::Role(role), Some(protocol)) => {
                format!(
                    "the protocol `{}` {} for its {}",
                    protocol.name,
                    latest_minor.version,
                    role.keyword()
                )
            }
            (Content::Migration, Some(protocol)) => format!(
                "the protocol `{}`, migrating {}.x up to {}.x",
                protocol.name,
                latest_minor.version.major - 1,
                latest_minor.version.major
            ),
            _ => format!("the types of a definition {}", latest_minor.version),
        };

        ["Generated by", GENERATOR, "from", &source].join(" ") + "; do not edit."
    }
}

impl Display for Module<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let plan = self.plan();
        let allocator = Allocator::default();
        let ts = Ts::new(&allocator);
        let codec = BinaryStatementBuilder::new(&ts, &Binary, &plan.layout);

        ts.add_header(&self.header());

        let mut body = self.generate_imports(&ts, &plan);

        if self.declares_types() && plan.definition.has_imported_types() {
            let imports = self.imports.unwrap_or_else(|| {
                panic!(
                    "{} imports a schema; pass the modules of the imported schemas with `with_imports`",
                    self.major.latest().version
                )
            });

            body.extend(imports.generate_imports(&ts, plan.definition.schema()));
            body.extend(imports.generate_exports(&ts, plan.definition.schema()));
        }

        if self.declares_types() || self.declares_protocol() {
            body.extend(codec.requirements().generate_patterns());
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
            let older = Plan::new(migration.older_versions);
            let migration = MigrationPlan::new(&older, &plan, self.major.migration())
                .expect("`Module::migration` checked the majors can be migrated between");

            body.push(MigrationClass::new(&ts, &migration).generate_declaration());
        }

        if let Some(protocol) = plan.protocol.as_ref().filter(|_| self.migration.is_none()) {
            if self.declares_protocol() {
                body.extend(Self::generate_protocol_declarations(&ts, &codec, protocol));
            }

            if let Content::Role(role) = self.content {
                body.extend(
                    RoleDeclarationBuilder::new(&ts, protocol.select_role(role))
                        .generate_declarations(),
                );
            }
        }

        f.write_str(&ts.print(body))
    }
}

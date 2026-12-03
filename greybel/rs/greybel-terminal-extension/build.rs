//! Writes `Command::is_drawing` from the `@drawing` variants of `schemas/terminal-extension`, so transactions in the
//! simulator collect the commands the schema names.

use std::path::{Path, PathBuf};

use typedef_schema::{Schema, TypeKind, VersionHistory};

struct SchemaSource {
    folder: PathBuf,
}

impl SchemaSource {
    const TAG: &str = "drawing";

    fn generate(&self) -> String {
        let history = VersionHistory::<Schema>::load(&self.folder)
            .unwrap_or_else(|error| panic!("{}: {error}", self.folder.display()));
        let version = history
            .latest()
            .expect("a version of the terminal extension");
        let Some(TypeKind::Union(variants)) = version
            .definition
            .find_declaration("Command")
            .map(|declaration| &declaration.kind)
        else {
            panic!("the terminal extension has a union Command");
        };
        let patterns: Vec<String> = variants
            .iter()
            .filter(|variant| variant.tags.has(Self::TAG))
            .map(|variant| format!("Self::{} {{ .. }}", variant.name))
            .collect();

        format!(
            "impl Command {{\n    /// A canvas or image command, tagged `@drawing` in the schema: a transaction collects it until its \
             `Commit`.\n    #[must_use]\n    pub const fn is_drawing(&self) -> bool {{\n        matches!(self, {})\n    }}\n}}\n",
            patterns.join(" | ")
        )
    }
}

fn main() {
    let source = SchemaSource {
        folder: Path::new(env!("SCHEMAS")).join("terminal-extension"),
    };
    let output = Path::new(&std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("drawing.rs");

    std::fs::write(&output, source.generate()).expect("the drawing commands are written");
    println!("cargo::rerun-if-changed={}", source.folder.display());
}

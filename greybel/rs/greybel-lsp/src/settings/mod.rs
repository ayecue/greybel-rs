mod options;

use std::collections::BTreeMap;

use greybel_project::{DiagnosticCode, DiagnosticLevel, SyntaxFeature};
use greybel_type_analyzer::InlayHintOptions;
use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(deserialize_with = "Settings::extensions")]
    pub file_extensions: Vec<String>,
    pub formatter: bool,
    pub autocomplete: bool,
    pub hoverdocs: bool,
    pub diagnostic: bool,
    pub strict_mode: bool,
    #[serde(deserialize_with = "Settings::syntax")]
    pub syntax: BTreeMap<SyntaxFeature, bool>,
    pub transpiler: TranspilerSettings,
    pub type_analyzer: TypeAnalyzerSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TranspilerSettings {
    pub beautify: BeautifySettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BeautifySettings {
    pub keep_parentheses: bool,
    pub indentation: IndentationKind,
    pub indentation_spaces: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum IndentationKind {
    #[default]
    Tab,
    Whitespace,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TypeAnalyzerSettings {
    pub exclude: String,
    #[serde(deserialize_with = "TypeAnalyzerSettings::diagnostics")]
    pub diagnostics: BTreeMap<DiagnosticCode, DiagnosticLevel>,
    pub inlay_hints: InlayHintSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InlayHintSettings {
    pub variable_types: bool,
    pub parameter_names: bool,
    pub parameter_types: bool,
    pub return_types: bool,
}

impl Default for InlayHintSettings {
    fn default() -> Self {
        let options = InlayHintOptions::default();

        Self {
            variable_types: options.variable_types,
            parameter_names: options.parameter_names,
            parameter_types: options.parameter_types,
            return_types: options.return_types,
        }
    }
}

impl Default for TypeAnalyzerSettings {
    fn default() -> Self {
        Self {
            exclude: "**/{node_modules,.*}/**".to_owned(),
            diagnostics: BTreeMap::new(),
            inlay_hints: InlayHintSettings::default(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            file_extensions: ["src", "gs", "ms"].map(str::to_owned).to_vec(),
            formatter: true,
            autocomplete: true,
            hoverdocs: true,
            diagnostic: true,
            strict_mode: false,
            syntax: BTreeMap::new(),
            transpiler: TranspilerSettings::default(),
            type_analyzer: TypeAnalyzerSettings::default(),
        }
    }
}

impl Default for BeautifySettings {
    fn default() -> Self {
        Self {
            keep_parentheses: false,
            indentation: IndentationKind::Tab,
            indentation_spaces: 2,
        }
    }
}

impl Settings {
    pub const SECTION: &str = "greybel";

    fn extensions<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum ExtensionInput {
            Joined(String),
            List(Vec<String>),
        }

        let extensions = match ExtensionInput::deserialize(deserializer)? {
            ExtensionInput::Joined(comma_list) => {
                comma_list.split(',').map(str::to_owned).collect()
            }
            ExtensionInput::List(list) => list,
        };

        Ok(extensions
            .into_iter()
            .map(|extension| extension.trim().trim_start_matches('.').to_owned())
            .filter(|extension| !extension.is_empty())
            .collect())
    }

    /// The syntax features turned on or off, without the names this version doesn't know, as editor settings for
    /// another version can have.
    fn syntax<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<SyntaxFeature, bool>, D::Error> {
        Ok(BTreeMap::<String, bool>::deserialize(deserializer)?
            .into_iter()
            .filter_map(|(name, on)| Some((name.parse().ok()?, on)))
            .collect())
    }
}

impl TypeAnalyzerSettings {
    /// The diagnostic levels by code, without the codes and levels this version doesn't know, as editor settings for
    /// another version can have.
    fn diagnostics<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<DiagnosticCode, DiagnosticLevel>, D::Error> {
        Ok(BTreeMap::<String, String>::deserialize(deserializer)?
            .into_iter()
            .filter_map(|(code, level)| Some((code.parse().ok()?, level.parse().ok()?)))
            .collect())
    }
}

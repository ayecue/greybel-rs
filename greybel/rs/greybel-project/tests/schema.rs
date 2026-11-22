//! `schemas/greybel`, which the types are generated from, agrees with the code it names: the analyzer's diagnostic
//! codes, the parser's syntax features and the bundler's defaults.

use greybel_bundler::{BuildOptions, Installer};
use greybel_core::SyntaxFeatures;
use greybel_project::{DiagnosticCode, Manifest, SyntaxFeature};
use greybel_type_analyzer::DiagnosticKind;

use crate::support::schema::member_texts;

#[test]
fn should_name_every_diagnostic_code_of_the_analyzer() {
    let codes: Vec<&str> = DiagnosticKind::ALL.iter().map(|kind| kind.code()).collect();

    assert_eq!(
        member_texts::<DiagnosticCode>(),
        codes,
        "schemas/greybel's DiagnosticCode has other codes than the analyzer"
    );
}

#[test]
fn should_name_every_syntax_feature_of_the_parser() {
    let names: Vec<&str> = SyntaxFeatures::NAMES
        .iter()
        .map(|&(name, _)| name)
        .collect();

    assert_eq!(
        member_texts::<SyntaxFeature>(),
        names,
        "schemas/greybel's SyntaxFeature has other features than the parser"
    );
}

#[test]
fn should_default_to_the_bundlers_ingame_folder_and_installer_length() {
    let build = Manifest::default().build;

    assert_eq!(
        (
            build.ingame_directory.as_str(),
            build.installer.max_chars as usize
        ),
        (
            BuildOptions::DEFAULT_INGAME_DIRECTORY,
            Installer::DEFAULT_MAX_CHARS
        )
    );
}

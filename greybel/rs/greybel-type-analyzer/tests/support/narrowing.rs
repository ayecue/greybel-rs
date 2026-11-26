use greybel_type_analyzer::{Analyzer, Dialect};

use super::{PATH, locals, miniscript_globals, uri, with_document};

pub const ITEM: &str = "item = 1\nif rnd then item = \"hello\"\n";
pub const THREE: &str = "item = 1\nif rnd then item = \"hello\"\nif rnd then item = {}\n";
pub const NULLABLE: &str = "item = null\nif rnd then item = \"hello\"\n";
pub const SHELL: &str = "m = {\"shell\": null}\nif rnd then m.shell = \"s\"\n";

pub fn branches(prelude: &str, condition: &str) -> Vec<String> {
    miniscript_globals(
        &format!(
            "{prelude}if {condition} then\n  positive = item\nelse\n  negative = item\nend if"
        ),
        &["positive", "negative"],
    )
}

pub fn function_locals(source: &str, index: usize, names: &[&str]) -> Vec<String> {
    let workspace = with_document(Dialect::GreyScript, source);
    let analysis = Analyzer::new(&workspace)
        .analysis(&uri(PATH))
        .expect("the document is loaded");

    locals(analysis, index, names)
}

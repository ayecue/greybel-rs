use std::path::Path;

use duplex_test_support::generated::GeneratedFolder;

pub fn create_terminal_text() -> GeneratedFolder {
    GeneratedFolder::create_typescript(
        Path::new(env!("GREYBEL_TS")).join("greyhack-terminal-text"),
        "greyhack-terminal-text",
    )
}

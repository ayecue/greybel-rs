//! Two programs that run one library file, with `value` a string in one and a number in the other.

use greybel_core::{Position, Range};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Database, Dialect, Workspace};

use super::workspace::load;

pub const LIBRARY: &str = "/app/library.src";

/// The lines of `/app/library.src`; positions in the tests are 1-based like the analyzer's.
pub const LIBRARY_SOURCE: &str = "copy = value\nfixed = 1\npick(copy)\nprint only_tex\n";

pub fn two_programs() -> Workspace<Database> {
    let provider = MemoryProvider::from_iter([
        (
            "/app/number.src",
            "value = 1\nonly_number = 1\npick = function(count, extra)\nend function\n#include \"library.src\"\n",
        ),
        (
            "/app/text.src",
            "value = \"x\"\nonly_text = 1\npick = function(name)\nend function\n#include \"library.src\"\n",
        ),
        (LIBRARY, LIBRARY_SOURCE),
    ]);

    load(
        Dialect::Greybel,
        &provider,
        &["/app/number.src", "/app/text.src"],
    )
}

/// All of `/app/library.src`.
pub fn library_range() -> Range {
    Range::new(Position::new(1, 1), Position::new(5, 1))
}

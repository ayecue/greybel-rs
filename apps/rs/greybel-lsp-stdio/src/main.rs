//! The `greybel-lsp` program; see [`LanguageServerProgram`].

use std::process::ExitCode;

use greybel_lsp_stdio::LanguageServerProgram;

fn main() -> ExitCode {
    LanguageServerProgram.run()
}

use std::process::ExitCode;

use greybel_lsp_stdio::LanguageServerProgram;

fn main() -> ExitCode {
    LanguageServerProgram.run()
}

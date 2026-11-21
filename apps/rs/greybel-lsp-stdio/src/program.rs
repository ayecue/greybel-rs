use std::io;
use std::process::ExitCode;

use crate::Driver;

/// The `greybel-lsp` program: serves the GreyScript language server on stdin/stdout. Rejects arguments except
/// `--stdio`, which is ignored for language-client compatibility.
#[derive(Debug, Default)]
pub struct LanguageServerProgram;

impl LanguageServerProgram {
    /// Serves the language server until the client ends it, with the exit code the client requested.
    #[must_use]
    pub fn run(self) -> ExitCode {
        let mut driver = Driver::new(io::stdin().lock(), io::stdout().lock());

        match driver.run() {
            Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
            Err(error) => {
                eprintln!("greybel-lsp: {error}");

                ExitCode::FAILURE
            }
        }
    }
}

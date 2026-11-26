use std::io;
use std::process::ExitCode;

use crate::Driver;

#[derive(Debug, Default)]
pub struct LanguageServerProgram;

impl LanguageServerProgram {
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

//! Serves one builder session as the app `greybel-builder-stdio` does, for tests: the TypeScript `greybel-builder`
//! package's tests, and the daemon's clients' tests, which start it as `greybel-builder`.

use std::process::ExitCode;

use clap::Parser;
use greybel_builder::BuilderProgram;

#[derive(Parser)]
struct ExampleBuilder {
    #[command(flatten)]
    program: BuilderProgram,
}

fn main() -> ExitCode {
    ExampleBuilder::parse().program.run()
}

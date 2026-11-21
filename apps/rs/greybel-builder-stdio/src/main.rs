//! The `greybel-builder` program: serves one builder protocol session on stdin/stdout, as a task of the daemon or for
//! one editor. Ends on protocol closure, stdin EOF, or when the daemon stops it.

use std::process::ExitCode;

use clap::Parser;
use greybel_builder::BuilderProgram;

#[derive(Parser)]
#[command(name = "greybel-builder")]
struct GreybelBuilder {
    #[command(flatten)]
    program: BuilderProgram,
}

fn main() -> ExitCode {
    GreybelBuilder::parse().program.run()
}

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

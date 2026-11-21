//! Serves one editor runtime as the app `greybel-runtime-stdio` does, without its terminal renderer, for tests: the
//! daemon's clients' tests start it as `greybel-runtime` with `--world <endpoint>`; the TypeScript `greybel-runtime`
//! package's tests start it without, and it generates a world for each launch.

use std::process::ExitCode;
use std::rc::Rc;

use clap::Parser;
use greybel_runtime::{RuntimeProgram, RuntimeServices};
use greybel_test_support::world::local::LocalWorldFactory;

#[derive(Parser)]
struct ExampleRuntime {
    #[command(flatten)]
    program: RuntimeProgram,
}

fn main() -> ExitCode {
    ExampleRuntime::parse()
        .program
        .run(RuntimeServices::default().with_worlds(Rc::new(LocalWorldFactory)))
}

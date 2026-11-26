use std::process::ExitCode;

use clap::Parser;
use greybel_runtime::{RuntimeProgram, RuntimeServices};
use greyhack_terminal_text::Renderer;

#[derive(Parser)]
#[command(name = "greybel-runtime")]
struct GreybelRuntime {
    #[command(flatten)]
    program: RuntimeProgram,
}

fn main() -> ExitCode {
    GreybelRuntime::parse()
        .program
        .run(RuntimeServices::default().with_attachment(|transport| {
            drop(tokio::task::spawn_local(Renderer::new(transport).serve()))
        }))
}

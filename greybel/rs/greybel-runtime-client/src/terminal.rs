//! Serves a program's terminal, the io protocol's page side, on a [`Stdout`] and a [`Stdin`].

use std::rc::Rc;

use duplex_core::{Channel, Driver};
use greybel_io::{KeyPollResult, Output, ReadFailure, Stdin, Stdout};
use greybel_io_web::protocol::{OutputBatch, OutputLimit, Page, PollKey, ReadKey, ReadLine};

/// Shows a program's output on `stdout` and handles its input requests through `stdin`.
pub struct TerminalServer;

impl TerminalServer {
    pub fn serve<D: Driver>(
        channel: &Channel<Page, D>,
        stdout: &Rc<dyn Stdout>,
        stdin: Rc<dyn Stdin>,
    ) {
        channel.on::<OutputBatch>({
            let stdout = Rc::clone(stdout);

            move |batch, _next| {
                for entry in batch.into_owned().entries.into_owned() {
                    match entry {
                        Output::Print { text, options } => stdout.print(&text, options),
                        Output::Clear => stdout.clear(),
                    }
                }

                stdout.flush();
            }
        });
        channel.on::<OutputLimit>({
            let stdout = Rc::clone(stdout);

            move |limit, _next| {
                stdout
                    .report_output_limit(usize::try_from(limit.excess_units).unwrap_or(usize::MAX));
            }
        });
        channel.handle({
            let stdin = Rc::clone(&stdin);

            move |request: ReadLine<'static>, response, _next| {
                let line = stdin.read_line(&request.prompt, request.echo);

                tokio::task::spawn_local(async move {
                    match line.await {
                        Ok(line) => response.respond(line),
                        Err(_) => response.fail(ReadFailure::Cancellation),
                    }
                });
            }
        });
        channel.handle({
            let stdin = Rc::clone(&stdin);

            move |request: ReadKey<'static>, response, _next| {
                let key = stdin.read_key(&request.prompt);

                tokio::task::spawn_local(async move {
                    match key.await {
                        Ok(key) => response.respond(key),
                        Err(_) => response.fail(ReadFailure::Cancellation),
                    }
                });
            }
        });
        channel.handle(move |_: PollKey, response, _next| {
            let key = stdin.try_read_key("");

            tokio::task::spawn_local(async move {
                response.respond(KeyPollResult {
                    key: key.await.ok().flatten(),
                });
            });
        });
    }
}

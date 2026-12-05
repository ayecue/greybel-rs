use std::rc::Rc;
use std::time::Duration;

use duplex_core::{Channel, Driver};
use greybel_io::{BatchSummary, KeyPollResult, Output, ReadFailure, Stdin, Stdout};
use greybel_io_web::protocol::{
    OutputBatch, OutputLimit, Page, PollKey, ReadKey, ReadLine, TextRevision, TransactionEnd,
};
use greybel_terminal_extension::{Failure, TransactionResult, TransactionStatus};

pub struct TerminalServer;

impl TerminalServer {
    pub fn serve<D: Driver>(
        channel: &Channel<Page, D>,
        stdout: &Rc<dyn Stdout>,
        stdin: Rc<dyn Stdin>,
    ) {
        channel.subscribe::<OutputBatch>({
            let stdout = Rc::clone(stdout);

            move |batch, _next| {
                let batch = batch.into_owned();

                for entry in batch.entries.into_owned() {
                    match entry {
                        Output::Print { text, options } => stdout.print(&text, options),
                        Output::Clear => stdout.clear(),
                    }
                }

                stdout.report_output_batch(BatchSummary {
                    prints: batch
                        .prints
                        .map(|prints| usize::try_from(prints).unwrap_or(usize::MAX)),
                    is_replacement: batch.replacement,
                    work_time: batch.work_microseconds.map(Duration::from_micros),
                });

                stdout.flush();
            }
        });
        channel.subscribe::<TextRevision>({
            let stdout = Rc::clone(stdout);

            move |text, _next| stdout.report_text_revision(text.original)
        });
        channel.subscribe::<TransactionEnd>({
            let stdout = Rc::clone(stdout);

            move |end, _next| {
                let status = match end.status {
                    "Success" => TransactionStatus::Success,
                    "OverLimit" => TransactionStatus::OverLimit,
                    "Abandonment" => TransactionStatus::Abandonment,
                    _ => TransactionStatus::Incomplete,
                };

                stdout.report_transaction(&TransactionResult {
                    transaction: end.transaction,
                    status,
                    arrival_count: end.arrival_count,
                    failures: end.failures.iter().map(|&kind| Failure { kind }).collect(),
                });
            }
        });
        channel.subscribe::<OutputLimit>({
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
            let poll = stdin.try_read_keys("");

            tokio::task::spawn_local(async move {
                let poll = poll.await.unwrap_or_default();

                response.respond(KeyPollResult {
                    key: poll.key,
                    presses: Some(poll.presses),
                    active_keys: Some(poll.active_keys),
                });
            });
        });
    }
}

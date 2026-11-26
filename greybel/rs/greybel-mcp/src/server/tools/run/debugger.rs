use std::collections::BTreeMap;
use std::time::Duration;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::{LaunchFailure, SourceBreakpoint};

use crate::server::program::{Outcome, Program, ProgramEvent, RuntimeEnvironment, StopReport};

/// A run that stops at breakpoints and `debugger` statements, reports each stop and continues on its own.
pub struct DebugRun {
    breakpoints: BTreeMap<Uri, Vec<SourceBreakpoint>>,
    report: StopReport,
}

impl DebugRun {
    pub const DEFAULT_STOPS: u32 = 20;
    pub const MAX_STOPS: u32 = 100;

    /// Stops at `breakpoints` and reports the `watch` values at each of the first `max_stops` stops.
    pub fn new(
        breakpoints: BTreeMap<Uri, Vec<SourceBreakpoint>>,
        watch: Vec<String>,
        max_stops: Option<u32>,
    ) -> Self {
        Self {
            breakpoints,
            report: StopReport::new(
                watch,
                max_stops
                    .unwrap_or(Self::DEFAULT_STOPS)
                    .clamp(1, Self::MAX_STOPS),
            ),
        }
    }

    /// Runs `program` until it exits or `timeout` of execution passes, not counting the time stopped; returns the
    /// report of the stops and the outcome.
    pub async fn run(
        mut self,
        program: &Program,
        environment: &RuntimeEnvironment,
        timeout: Duration,
    ) -> Result<(String, Outcome), LaunchFailure> {
        let runtime = program.start_runtime(environment).await?;

        for (uri, lines) in &self.breakpoints {
            let verification = runtime
                .runtime()
                .set_breakpoints(&uri.to_string(), lines)
                .await;

            self.report
                .add_breakpoint_rejections(&FsProvider::display_path(uri), &verification);
        }

        let mut program_run = runtime.launch(&program.launch);
        let mut execution_budget = timeout;
        let outcome = loop {
            let wait_start = tokio::time::Instant::now();

            match program_run.next_event(wait_start + execution_budget).await {
                ProgramEvent::Exit(exit) => break program_run.outcome(exit, false),
                ProgramEvent::Stop(notice) => {
                    execution_budget = execution_budget.saturating_sub(wait_start.elapsed());
                    self.report.add_stop(program_run.runtime(), &notice).await;

                    if self.report.is_full() {
                        for uri in self.breakpoints.keys() {
                            program_run
                                .runtime()
                                .set_breakpoints(&uri.to_string(), &[])
                                .await;
                        }
                    }

                    program_run.runtime().resume();
                }
                ProgramEvent::Input(request) => request.cancel(),
                ProgramEvent::Deadline => {
                    let exit = program_run.terminate().await;

                    break program_run.outcome(exit, true);
                }
            }
        };

        Ok((self.report.text(), outcome))
    }
}

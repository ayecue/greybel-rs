use std::fmt::Write as _;
use std::rc::Rc;
use std::time::Duration;

use greybel_runtime::protocol::LaunchFailure;
use greybel_runtime_world::WorldSource;
use scheduler::TokioScheduler;
use tokio::time::Instant;

use crate::server::program::{Outcome, Program};
use crate::server::request::LaunchFailureText;

/// Programs that start together in one world.
#[derive(Default)]
pub struct ProgramGroup {
    members: Vec<GroupMember>,
}

struct GroupMember {
    label: String,
    program: Program,
    start_delay: Duration,
}

impl ProgramGroup {
    /// Adds `program` named `name` (its number otherwise), starting `start_delay_seconds` after the first.
    pub fn add(
        &mut self,
        name: Option<String>,
        program: Program,
        start_delay_seconds: Option<f64>,
    ) {
        let number = self.members.len() + 1;

        self.members.push(GroupMember {
            label: name.map_or_else(|| number.to_string(), |name| format!("{number} \"{name}\"")),
            program,
            start_delay: start_delay_seconds
                .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
                .map_or(Duration::ZERO, Duration::from_secs_f64)
                .min(Program::MAX_TIMEOUT),
        });
    }

    /// Runs the programs in one world of `source` until each exits or `timeout` after the start passes; returns each
    /// program's exit status and terminal text.
    pub async fn run(
        self,
        source: &WorldSource,
        timeout: Duration,
    ) -> Result<String, LaunchFailure> {
        let seed = self
            .members
            .first()
            .and_then(|member| member.program.seed())
            .unwrap_or_default()
            .to_owned();
        let worlds = source
            .launch_shared_worlds(
                &seed,
                Rc::new(TokioScheduler::new()),
                self.members.len(),
                |failure| eprintln!("the programs use a world of their own: {failure}"),
            )
            .await?;
        let start = Instant::now();
        let deadline = start + timeout;
        let tasks: Vec<_> = self
            .members
            .into_iter()
            .zip(worlds)
            .map(|(member, world)| {
                let label = member.label;
                let task = tokio::task::spawn_local(async move {
                    tokio::time::sleep_until(start + member.start_delay).await;

                    member.program.start(Some(world)).finish(deadline).await
                });

                (label, task)
            })
            .collect();
        let mut text = String::new();

        for (label, task) in tasks {
            let outcome = task
                .await
                .unwrap_or_else(|_| Outcome::of_launch_failure(LaunchFailure::Unavailable));
            let summary = outcome
                .summary(timeout)
                .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

            let _ = write!(
                text,
                "{}Program {label}: {summary}\nTerminal:\n{}",
                if text.is_empty() { "" } else { "\n\n" },
                outcome.screen
            );
        }

        Ok(text)
    }
}

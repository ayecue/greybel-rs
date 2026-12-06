use crate::failure::{DeployFailure, DeploySubject};
use crate::line::DeployLine;
use crate::plan::DeployPlan;
use crate::report::DeployReport;
use crate::schema::Progress;
use crate::session::DeploySession;
use crate::target::{DeployInput, DeployTarget};

pub struct Deployer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployStep {
    pub progress: Progress,
    /// Writes reported so far.
    pub write_count: u32,
    /// The write count of the script's plan, 0 before it reports one.
    pub write_total: u32,
}

impl Deployer {
    pub async fn deploy<T: DeployTarget>(
        plan: DeployPlan,
        target: &T,
        mut on_progress: impl FnMut(DeployStep),
    ) -> Result<DeployReport, DeployFailure> {
        let subject = DeploySubject {
            target: T::NAME,
            asset_folder: plan.asset_folder().map(str::to_owned),
        };
        let title = plan.title.clone();
        let session = DeploySession::new(plan);
        let script = session.script();
        let input = DeployInput::new(session);
        let mut write_count = 0;
        let mut write_total = 0;
        let message = target
            .run(&script, title.as_deref(), &input, |line| {
                for progress in DeployLine::read::<Progress>(line).unwrap_or_default() {
                    match &progress {
                        Progress::Plan {
                            write_count: total, ..
                        } => write_total = *total,
                        Progress::Write { .. } => write_count += 1,
                        _ => {}
                    }

                    on_progress(DeployStep {
                        progress,
                        write_count,
                        write_total,
                    });
                }
            })
            .await
            .map_err(|failure| DeployFailure::from_target(failure, subject.clone()))?;

        input
            .finish(message)
            .map_err(|message| DeployFailure::Script { subject, message })
    }
}

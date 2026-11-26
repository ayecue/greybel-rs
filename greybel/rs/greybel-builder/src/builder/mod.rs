mod router;
mod state;
mod task;

use std::pin::pin;
use std::rc::Rc;

use duplex_core::{Driver, Transport};
use futures_util::future::{join, select};
use router::BuilderHandler;
pub(crate) use state::BuilderState;
use task::{GameCheck, ResultResponder as _, Task};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::GameProbe;
use crate::protocol::BuilderRouter as _;

pub struct Builder<D: Driver> {
    state: Rc<BuilderState<D>>,
    tasks: UnboundedReceiver<Task>,
    checks: UnboundedReceiver<GameCheck>,
}

impl<D: Driver> Builder<D> {
    #[must_use]
    pub fn new(transport: &Transport<D>) -> Self {
        let (task_sender, tasks) = mpsc::unbounded_channel();
        let (check_sender, checks) = mpsc::unbounded_channel();
        let state = Rc::new(BuilderState::new(transport));

        BuilderHandler {
            tasks: task_sender,
            checks: check_sender,
        }
        .attach(&state.builder);

        Self {
            state,
            tasks,
            checks,
        }
    }

    pub async fn serve(self) {
        let Self {
            state,
            mut tasks,
            mut checks,
        } = self;
        let close_event = pin!(state.builder.close_event());
        let builds = async {
            while let Some(task) = tasks.recv().await {
                match task {
                    Task::Build(build, responder) => {
                        responder.settle(
                            crate::BuildRun::new(&build, &*state)
                                .run(|resolution| state.provider(resolution))
                                .await,
                        );
                    }
                    Task::Import(import, responder) => {
                        responder.settle(
                            crate::ImportRun::new(&import, &*state)
                                .run(|resolution| state.provider(resolution))
                                .await,
                        );
                    }
                }
            }
        };
        let game_checks = async {
            let mut probe = GameProbe::default();

            while let Some(GameCheck(check, responder)) = checks.recv().await {
                responder.settle(probe.check(check.port).await);
            }
        };

        select(pin!(join(builds, game_checks)), close_event).await;
    }
}

use duplex_core::{NextMessage, Responder};
use tokio::sync::mpsc::UnboundedSender;

use super::task::{GameCheck, Settle as _, Task};
use crate::protocol::{
    Build, BuildFailure, BuildResult, BuilderRouter, CheckGame, GameSession, Import, Transform,
};

/// Queues build and import tasks in editor order and game checks in their own order; handles transformations
/// synchronously.
pub(super) struct BuilderHandler {
    pub(super) tasks: UnboundedSender<Task>,
    pub(super) checks: UnboundedSender<GameCheck>,
}

impl BuilderHandler {
    /// Queues `task` for the service loop. A terminated loop drops the responder, closing the editor's response channel.
    fn queue(&self, task: Task) {
        let _ = self.tasks.send(task);
    }
}

impl BuilderRouter for BuilderHandler {
    fn on_build(
        &self,
        message: Build<'static>,
        responder: Responder<BuildResult, BuildFailure>,
        _next: NextMessage<Build<'static>>,
    ) {
        self.queue(Task::Build(message, responder));
    }

    fn on_import(
        &self,
        message: Import<'static>,
        responder: Responder<u32, BuildFailure>,
        _next: NextMessage<Import<'static>>,
    ) {
        self.queue(Task::Import(message, responder));
    }

    fn on_check_game(
        &self,
        message: CheckGame,
        responder: Responder<GameSession, BuildFailure>,
        _next: NextMessage<CheckGame>,
    ) {
        let _ = self.checks.send(GameCheck(message, responder));
    }

    fn on_transform(
        &self,
        message: Transform<'static>,
        responder: Responder<String, BuildFailure>,
        _next: NextMessage<Transform<'static>>,
    ) {
        responder.settle(message.run());
    }
}

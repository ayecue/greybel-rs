use duplex_core::Responder;

use crate::protocol::{Build, BuildFailure, BuildResult, CheckGame, GameSession, Import};

pub(super) enum Task {
    Build(Box<Build<'static>>, Responder<BuildResult, BuildFailure>),
    Import(Import<'static>, Responder<u32, BuildFailure>),
}

pub(super) struct GameCheck(pub CheckGame, pub Responder<GameSession, BuildFailure>);

pub(super) trait ResultResponder<R, F> {
    fn settle(self, result: Result<R, F>);
}

impl<R, F> ResultResponder<R, F> for Responder<R, F> {
    fn settle(self, result: Result<R, F>) {
        match result {
            Ok(response) => self.respond(response),
            Err(failure) => self.fail(failure),
        }
    }
}

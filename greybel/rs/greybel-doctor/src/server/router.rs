use duplex_core::{NextMessage, Responder};
use greyhack_setup::StatusReport;
use tokio::sync::mpsc::UnboundedSender;

use crate::protocol::{
    ApplyFix, ChangeGame, Check, CheckerRouter, DescribeGame, DoctorContext, DoctorFailure,
    GameChange,
};
use crate::report::{DoctorReport, Fix};

pub(super) enum Request {
    Check(DoctorContext, Responder<DoctorReport, DoctorFailure>),
    Fix(Fix, DoctorContext, Responder<DoctorReport, DoctorFailure>),
    DescribeGame(Option<String>, Responder<StatusReport, DoctorFailure>),
    ChangeGame(
        Option<String>,
        GameChange,
        Responder<StatusReport, DoctorFailure>,
    ),
}

pub(super) struct CheckerHandler {
    pub(super) requests: UnboundedSender<Request>,
}

impl CheckerHandler {
    fn queue(&self, request: Request) {
        let _ = self.requests.send(request);
    }
}

impl CheckerRouter for CheckerHandler {
    fn handle_check(
        &self,
        message: Check,
        responder: Responder<DoctorReport, DoctorFailure>,
        _next: NextMessage<Check>,
    ) {
        self.queue(Request::Check(message.context, responder));
    }

    fn handle_apply_fix(
        &self,
        message: ApplyFix,
        responder: Responder<DoctorReport, DoctorFailure>,
        _next: NextMessage<ApplyFix>,
    ) {
        self.queue(Request::Fix(message.fix, message.context, responder));
    }

    fn handle_describe_game(
        &self,
        message: DescribeGame<'static>,
        responder: Responder<StatusReport, DoctorFailure>,
        _next: NextMessage<DescribeGame<'static>>,
    ) {
        self.queue(Request::DescribeGame(
            message.game.map(|game| game.into_owned()),
            responder,
        ));
    }

    fn handle_change_game(
        &self,
        message: ChangeGame<'static>,
        responder: Responder<StatusReport, DoctorFailure>,
        _next: NextMessage<ChangeGame<'static>>,
    ) {
        self.queue(Request::ChangeGame(
            message.game.map(|game| game.into_owned()),
            message.change,
            responder,
        ));
    }
}

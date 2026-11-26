use std::path::{Path, PathBuf};

use calculator::{Add, CalculatorRouter};
use duplex_core::{IncomingStream, NextMessage, PendingConnection, Responder, StreamResponder};
use login::{Credentials, Denial, Login, ServiceRouter, Session, Whoami};

pub mod units {
    typecast_macros::include_schema!("$DUPLEX/conformance/units", major = 1, codecs = [binary]);
}

pub mod measure {
    duplex_core::include_protocol!(
        "$DUPLEX/conformance/measure",
        major = 1,
        role = provider,
        imports = { units = crate::conformance::units }
    );
}

pub mod calculator {
    duplex_core::include_protocol!("$DUPLEX/conformance/calculator", major = 1, role = provider);
}

pub mod user {
    duplex_core::include_protocol!("$DUPLEX/conformance/calculator", major = 1, role = client);
}

pub mod calculator_v2 {
    duplex_core::include_protocol!("$DUPLEX/conformance/calculator", major = 2, role = provider);
}

pub mod migration {
    use duplex_core::ErrorCode;

    use super::{calculator as v1, calculator_v2 as v2};

    duplex_core::include_migration!(
        "$DUPLEX/conformance/calculator",
        from = 1,
        older = super::calculator,
        newer = super::calculator_v2
    );

    pub struct Upgrade;

    impl CalculationMigration1 for Upgrade {
        fn migrate_add(&self, message: v1::Add) -> Result<v2::Add<'static>, ErrorCode> {
            Ok(v2::Add {
                terms: vec![message.a, message.b].into(),
            })
        }
    }
}

pub mod login {
    duplex_core::include_protocol!("$DUPLEX/conformance/login", major = 1, role = provider);
}

pub mod member {
    duplex_core::include_protocol!("$DUPLEX/conformance/login", major = 1, role = client);
}

pub mod vault {
    duplex_core::include_protocol!("$DUPLEX/conformance/vault", major = 1, role = provider);
}

pub mod legacy {
    duplex_core::include_protocol!("$DUPLEX/conformance/legacy", major = 1, role = provider);
}

pub mod sensor {
    duplex_core::include_protocol!("$DUPLEX/conformance/tags", major = 1, role = provider);
}

pub mod layouts {
    duplex_core::include_types!("$DUPLEX/conformance/layouts", major = 1);
}

#[must_use]
pub fn resolve_definition_path(name: &str) -> PathBuf {
    Path::new(env!("DUPLEX")).join("conformance").join(name)
}

pub struct Adder;

impl CalculatorRouter for Adder {
    fn handle_add(&self, request: Add, response: Responder<i64>, _next: NextMessage<Add>) {
        response.respond(request.a + request.b);
    }
}

pub async fn count_to<S>(end: u32, start: S, responder: StreamResponder<S, u64, u32>) {
    let mut items = responder.start(start);

    for number in 1..=end {
        if items.send(number).await.is_err() {
            return;
        }
    }

    items.end((1..=u64::from(end)).sum());
}

pub async fn sum_terms((mut terms, responder): (IncomingStream<(), i64>, Responder<i64>)) {
    let mut sum = 0;

    while let Some(term) = terms.next().await {
        match term {
            Ok(term) => sum += term,
            Err(_) => return,
        }
    }

    responder.respond(sum);
}

#[must_use]
pub fn create_credentials() -> Credentials {
    Credentials {
        user: "ada".to_owned(),
        token: "t0k".to_owned(),
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "a connect handler takes the opening's payload"
)]
pub fn sign_in(credentials: Credentials, connection: PendingConnection<Login>) {
    match (credentials.user.as_str(), credentials.token.as_str()) {
        ("ada", "t0k") => connection.accept(Session {
            greeting: format!("hello, {}", credentials.user),
        }),
        ("ada", _) => connection.deny(Denial::WrongToken),
        _ => connection.deny(Denial::UnknownUser),
    }
}

pub struct Directory;

impl ServiceRouter for Directory {
    fn handle_connect(&self, credentials: Credentials, connection: PendingConnection<Login>) {
        sign_in(credentials, connection);
    }

    fn handle_whoami(
        &self,
        _message: Whoami,
        responder: Responder<String>,
        _next: NextMessage<Whoami>,
    ) {
        responder.respond("ada".to_owned());
    }
}

#[cfg(feature = "tokio")]
pub use service::{CalculatorService, serve_calculator};

#[cfg(feature = "tokio")]
mod service {
    use std::collections::BTreeMap;

    use duplex_core::{
        Channel, ChannelOptions, Driver, IncomingStream, NextMessage, NextNotification, Responder,
        StreamResponder, Transport,
    };
    use tokio::task;

    use super::calculator_v2::{
        Add, Calculator, CalculatorRouter, Count, Divide, DivisionFailure, Log, LogRef, Phase,
        Progress, Quotient, Sum,
    };
    use super::migration::{CalculationMigration1 as _, Upgrade};
    use super::{count_to, sum_terms};

    pub struct CalculatorService<D: Driver>(pub Channel<Calculator, D>);

    impl<D: Driver> CalculatorRouter for CalculatorService<D> {
        fn handle_log(&self, message: LogRef<'_>, _next: NextNotification<Log<'static>>) {
            let progress = Progress {
                phase: Phase::Active,
                done_share: None,
                steps: Vec::new().into(),
                counts: BTreeMap::new(),
                note: Some(Some(message.text.into())),
                eta: None,
            };
            let _ = self.0.send(&progress);
        }

        fn handle_add(
            &self,
            message: Add<'static>,
            responder: Responder<i64>,
            _next: NextMessage<Add<'static>>,
        ) {
            responder.respond(message.terms.iter().sum());
        }

        fn handle_divide(
            &self,
            message: Divide,
            responder: Responder<Quotient, DivisionFailure>,
            _next: NextMessage<Divide>,
        ) {
            if message.divisor == 0 {
                responder.fail(DivisionFailure::ByZero);

                return;
            }

            responder.respond(Quotient::WithRemainder {
                value: message.dividend / message.divisor,
                remainder: message.dividend % message.divisor,
            });
        }

        fn handle_count(
            &self,
            message: Count,
            responder: StreamResponder<Phase, u64, u32>,
            _next: NextMessage<Count>,
        ) {
            task::spawn_local(count_to(message.to, Phase::Active, responder));
        }

        fn handle_sum(
            &self,
            _message: Sum,
            stream_pair: (IncomingStream<(), i64>, Responder<i64>),
            _next: NextMessage<Sum>,
        ) {
            task::spawn_local(sum_terms(stream_pair));
        }
    }

    pub fn serve_calculator<D: Driver>(transport: Transport<D>) {
        let channel = Channel::<Calculator, _>::new(&transport, ChannelOptions::default());

        Upgrade.attach(&channel);
        CalculatorService(channel.clone()).attach(&channel);
        task::spawn_local(async move {
            channel.close_event().await;
            drop(transport);
        });
    }
}

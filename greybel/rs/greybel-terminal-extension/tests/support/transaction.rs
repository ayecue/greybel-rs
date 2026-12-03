use std::time::Duration;

use greybel_terminal_extension::{
    CanvasLayer, Command, Failure, TransactionBuffer, TransactionResult, TransactionStep,
};
use serde_json::Value;

use super::CommandFixture;

/// A case of `fixtures/transactions.json`, which the message hook's tests run too.
pub struct TransactionFixture {
    pub name: String,
    steps: Vec<TransactionFixtureStep>,
    pub results: Vec<TransactionResult>,
    pub execution_names: Vec<String>,
}

enum TransactionFixtureStep {
    Line(Vec<Command>),
    Wait(Duration),
}

/// What a terminal did with a case's commands.
pub struct TransactionRun {
    pub results: Vec<TransactionResult>,
    pub execution_names: Vec<String>,
}

impl TransactionFixture {
    pub fn read_all() -> Vec<Self> {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../fixtures/transactions.json"))
                .expect("valid fixtures");

        cases
            .iter()
            .map(|case| Self {
                name: case["name"].as_str().expect("a name").to_owned(),
                steps: case["steps"]
                    .as_array()
                    .expect("steps")
                    .iter()
                    .map(TransactionFixtureStep::read)
                    .collect(),
                results: CommandFixture::decode_json(&case["results"]),
                execution_names: case["executed"]
                    .as_array()
                    .expect("executed commands")
                    .iter()
                    .map(|name| name.as_str().expect("a name").to_owned())
                    .collect(),
            })
            .collect()
    }

    pub fn run(&self) -> TransactionRun {
        let mut buffer = TransactionBuffer::default();
        let mut layer = CanvasLayer::default();
        let mut now = Duration::ZERO;
        let mut run = TransactionRun {
            results: Vec::new(),
            execution_names: Vec::new(),
        };

        for step in &self.steps {
            let commands = match step {
                TransactionFixtureStep::Wait(duration) => {
                    now += *duration;
                    continue;
                }
                TransactionFixtureStep::Line(commands) => commands,
            };

            for command in commands {
                run.results.extend(buffer.expire(now));

                match buffer.receive(command.clone(), now, layer.memory()) {
                    TransactionStep::Execute(command) => {
                        let _ = run.execute(&mut layer, &command);
                    }
                    TransactionStep::Collect => {}
                    TransactionStep::Apply {
                        commands,
                        mut result,
                    } => {
                        for command in commands {
                            if run.execute(&mut layer, &command).is_err() {
                                result.failures.push(Failure {
                                    kind: command.index(),
                                });
                            }
                        }

                        run.results.push(result);
                    }
                    TransactionStep::Report(result) => run.results.push(result),
                }
            }
        }

        run
    }
}

impl TransactionFixtureStep {
    fn read(step: &Value) -> Self {
        if let Some(seconds) = step["seconds"].as_u64() {
            return Self::Wait(Duration::from_secs(seconds));
        }

        let commands: Vec<Command> = CommandFixture::decode_json(&step["commands"]);
        let repeat = step["repeat"].as_u64().map_or(1, |repeat| {
            usize::try_from(repeat).expect("a small repeat count")
        });

        Self::Line(std::iter::repeat_n(commands, repeat).flatten().collect())
    }
}

impl TransactionRun {
    fn execute(
        &mut self,
        layer: &mut CanvasLayer,
        command: &Command,
    ) -> Result<(), greybel_terminal_extension::CommandError> {
        self.execution_names.push(command.name().to_owned());

        layer.apply(command)
    }
}

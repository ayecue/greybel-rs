use std::time::Duration;

use crate::{Command, SceneLayer, TransactionResult, TransactionStatus};

/// The transaction a program's terminal collects commands for, between `Begin` and `Commit`. The message hook has
/// the same state machine; both are tested against `tests/fixtures/transactions.json`.
#[derive(Debug, Default)]
pub struct TransactionBuffer {
    open: Option<OpenTransaction>,
}

#[derive(Debug)]
struct OpenTransaction {
    transaction: u32,
    start: Duration,
    commands: Vec<Command>,
    arrival_count: u32,
    memory: usize,
    is_over_limit: bool,
}

/// What a terminal does with a command that arrived.
#[derive(Debug, Clone, PartialEq)]
pub enum TransactionStep {
    Execute(Command),
    /// The open transaction collected the command, or discarded it after passing the memory limit.
    Collect,
    /// Executes `commands` in order within one update, then reports `result` with their failures added.
    Apply {
        commands: Vec<Command>,
        result: TransactionResult,
    },
    /// Reports a transaction that ended without executing anything.
    Report(TransactionResult),
}

impl TransactionBuffer {
    pub const TIME_LIMIT: Duration = Duration::from_secs(30);

    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Discards the open transaction when it began `TIME_LIMIT` or longer before `now`.
    pub fn expire(&mut self, now: Duration) -> Option<TransactionResult> {
        self.open
            .take_if(|open| now.saturating_sub(open.start) >= Self::TIME_LIMIT)
            .map(|open| open.end(TransactionStatus::Abandoned))
    }

    /// `memory` is the bytes the images and the scene use, which the collected commands count toward.
    pub fn receive(&mut self, command: Command, now: Duration, memory: usize) -> TransactionStep {
        match command {
            Command::Begin { transaction }
                if self
                    .open
                    .as_ref()
                    .is_some_and(|open| open.transaction == transaction) =>
            {
                TransactionStep::Collect
            }
            Command::Begin { transaction } => self
                .open
                .replace(OpenTransaction::new(transaction, now))
                .map_or(TransactionStep::Collect, |previous| {
                    TransactionStep::Report(previous.end(TransactionStatus::Abandoned))
                }),
            Command::Commit {
                transaction,
                command_count,
            } => match self.open.take_if(|open| open.transaction == transaction) {
                Some(open) if open.is_over_limit => {
                    TransactionStep::Report(open.end(TransactionStatus::OverLimit))
                }
                Some(open) if open.arrival_count == command_count => TransactionStep::Apply {
                    result: TransactionResult {
                        transaction,
                        status: TransactionStatus::Applied,
                        received: open.arrival_count,
                        failures: Vec::new(),
                    },
                    commands: open.commands,
                },
                Some(open) => TransactionStep::Report(open.end(TransactionStatus::Incomplete)),
                None => TransactionStep::Report(TransactionResult {
                    transaction,
                    status: TransactionStatus::Incomplete,
                    received: 0,
                    failures: Vec::new(),
                }),
            },
            command if !command.is_drawing() => TransactionStep::Execute(command),
            command => match &mut self.open {
                Some(open) => {
                    open.add(command, memory);

                    TransactionStep::Collect
                }
                None => TransactionStep::Execute(command),
            },
        }
    }

    /// The program ended: the open transaction is discarded without a result.
    pub fn clear(&mut self) {
        self.open = None;
    }
}

impl OpenTransaction {
    const fn new(transaction: u32, start: Duration) -> Self {
        Self {
            transaction,
            start,
            commands: Vec::new(),
            arrival_count: 0,
            memory: 0,
            is_over_limit: false,
        }
    }

    fn add(&mut self, command: Command, memory: usize) {
        self.arrival_count = self.arrival_count.saturating_add(1);

        if self.is_over_limit {
            return;
        }

        self.memory += command.memory();

        if memory + self.memory > SceneLayer::MEMORY_LIMIT {
            self.is_over_limit = true;
            self.commands = Vec::new();
            self.memory = 0;

            return;
        }

        self.commands.push(command);
    }

    fn end(self, status: TransactionStatus) -> TransactionResult {
        TransactionResult {
            transaction: self.transaction,
            status,
            received: self.arrival_count,
            failures: Vec::new(),
        }
    }
}

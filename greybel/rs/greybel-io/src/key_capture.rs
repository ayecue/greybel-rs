use std::collections::VecDeque;

use greybel_terminal_extension::{CommandLine, DockSide, Failure, Response, TerminalSize};

/// Key capture of Greybel's terminal extension (`greybel.patch`), as the message hook implements it in Grey Hack:
/// presses and command failures are recorded, and `poll_input` reads the newest `Snapshot` response instead of a key.
#[derive(Debug, Default)]
pub struct KeyCapture {
    is_active: bool,
    snapshot_number: u32,
    request: u32,
    snapshot_request: u32,
    is_snapshot_requested: bool,
    presses: RecordQueue<String>,
    failures: RecordQueue<Failure>,
    truncation: Option<Record<()>>,
    pressed_keys: Vec<String>,
    last_state: Option<TerminalState>,
    last_pressed_keys: Vec<String>,
    snapshot: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalState {
    pub size: TerminalSize,
    pub text_size: TerminalSize,
    pub dock: DockSide,
    pub memory: u32,
}

#[derive(Debug)]
struct Record<T> {
    snapshot_number: Option<u32>,
    value: T,
}

/// `offset` counts the records removed from the front, so record indexes stay stable for the program.
#[derive(Debug)]
struct RecordQueue<T> {
    records: VecDeque<Record<T>>,
    offset: u32,
}

impl KeyCapture {
    const FAILURE_LIMIT: usize = 16;
    const PRESS_LIMIT: usize = 64;

    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.is_active
    }

    pub fn set_active(&mut self, is_active: bool) {
        if self.is_active == is_active {
            return;
        }

        self.is_active = is_active;
        self.is_snapshot_requested = false;
        self.presses.clear();
        self.failures.clear();
        self.truncation = None;
        self.pressed_keys.clear();
        self.last_state = None;
        self.last_pressed_keys.clear();
        self.snapshot = None;
    }

    pub fn request_snapshot(&mut self, request: u32, acknowledgement: u32) {
        if !self.is_active {
            return;
        }

        let acknowledgement = acknowledgement.min(self.snapshot_number);

        self.presses.acknowledge(acknowledgement);
        self.failures.acknowledge(acknowledgement);

        if self.truncation.as_ref().is_some_and(|record| {
            record
                .snapshot_number
                .is_some_and(|number| number <= acknowledgement)
        }) {
            self.truncation = None;
        }

        self.request = self.request.max(request);
        self.is_snapshot_requested = true;
    }

    pub fn record_failure(&mut self, kind: &str, message: String) {
        if self.is_active {
            self.failures.push(
                Failure {
                    kind: kind.to_owned(),
                    message,
                },
                Self::FAILURE_LIMIT,
            );
        }
    }

    pub fn record_truncation(&mut self) {
        if self.is_active {
            self.truncation = Some(Record {
                snapshot_number: None,
                value: (),
            });
        }
    }

    pub fn poll(
        &mut self,
        presses: Vec<String>,
        pressed_keys: Vec<String>,
        state: impl FnOnce() -> TerminalState,
    ) -> String {
        for press in presses {
            self.presses.push(press, Self::PRESS_LIMIT);
        }

        self.pressed_keys = pressed_keys;

        if self.is_snapshot_requested {
            self.update_snapshot(state());
        }

        self.snapshot.clone().unwrap_or_default()
    }

    fn update_snapshot(&mut self, state: TerminalState) {
        let has_records = self.presses.has_unsent()
            || self.failures.has_unsent()
            || self
                .truncation
                .as_ref()
                .is_some_and(|record| record.snapshot_number.is_none());

        if !has_records
            && self.request == self.snapshot_request
            && self.last_state == Some(state)
            && self.last_pressed_keys == self.pressed_keys
        {
            return;
        }

        self.snapshot_number += 1;
        self.is_snapshot_requested = false;
        self.snapshot_request = self.request;
        self.presses.assign(self.snapshot_number);
        self.failures.assign(self.snapshot_number);

        if let Some(record) = &mut self.truncation {
            record.snapshot_number.get_or_insert(self.snapshot_number);
        }

        let response = Response::Snapshot {
            number: self.snapshot_number,
            request: self.request,
            width: state.size.width,
            height: state.size.height,
            text_width: state.text_size.width,
            text_height: state.text_size.height,
            dock: state.dock,
            presses: self.presses.values(),
            press_offset: self.presses.offset,
            pressed_keys: self.pressed_keys.clone(),
            failures: self.failures.values(),
            failure_offset: self.failures.offset,
            is_output_truncated: self.truncation.is_some(),
            memory: state.memory,
        };

        self.snapshot = Some(CommandLine::write_response(&response));
        self.last_state = Some(state);
        self.last_pressed_keys.clone_from(&self.pressed_keys);
    }
}

impl<T> Default for RecordQueue<T> {
    fn default() -> Self {
        Self {
            records: VecDeque::new(),
            offset: 0,
        }
    }
}

impl<T: Clone> RecordQueue<T> {
    fn push(&mut self, value: T, limit: usize) {
        if self.records.len() < limit {
            self.records.push_back(Record {
                snapshot_number: None,
                value,
            });
        }
    }

    fn acknowledge(&mut self, snapshot_number: u32) {
        while self.records.front().is_some_and(|record| {
            record
                .snapshot_number
                .is_some_and(|number| number <= snapshot_number)
        }) {
            self.records.pop_front();
            self.offset += 1;
        }
    }

    fn clear(&mut self) {
        self.offset += u32::try_from(self.records.len()).unwrap_or(u32::MAX);
        self.records.clear();
    }

    fn has_unsent(&self) -> bool {
        self.records
            .iter()
            .any(|record| record.snapshot_number.is_none())
    }

    fn assign(&mut self, snapshot_number: u32) {
        for record in &mut self.records {
            record.snapshot_number.get_or_insert(snapshot_number);
        }
    }

    fn values(&self) -> Vec<T> {
        self.records
            .iter()
            .map(|record| record.value.clone())
            .collect()
    }
}

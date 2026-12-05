use std::collections::VecDeque;

use crate::{
    CommandLine, DockSide, FailureEntry, FailureHistory, KeyHistory, KeyPress, Response,
    TerminalSize, TransactionHistory, TransactionResult,
};

/// What a snapshot reports of the terminal besides its records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalState {
    pub size: TerminalSize,
    pub text_size: TerminalSize,
    pub dock: DockSide,
    pub memory: u32,
}

/// The records of a terminal from the program's `Hello` on, as the message hook and Greybel's simulator record them:
/// key presses, keys down, failed commands, transaction results and truncated updates, and when a snapshot of them
/// goes to the program's input. Times are milliseconds on the terminal's clock.
#[derive(Debug, Default)]
pub struct SnapshotRecorder {
    presses: History<KeyPress>,
    press_count: u32,
    failures: History<FailureEntry>,
    failure_count: u32,
    transactions: History<TransactionResult>,
    key_down: Vec<u16>,
    truncation_count: u32,
    is_changed: bool,
    is_prompt_shown: bool,
    pushed_state: Option<TerminalState>,
}

/// The entries of the last `SnapshotRecorder::WINDOW` milliseconds, at most `limit`, with their times.
#[derive(Debug)]
struct History<T> {
    entries: VecDeque<(T, u32)>,
    /// The time of the newest entry removed for the limit.
    missing_time: Option<u32>,
}

impl SnapshotRecorder {
    const FAILURE_LIMIT: usize = 16;
    const PRESS_LIMIT: usize = 64;
    const TRANSACTION_LIMIT: usize = 16;
    /// Milliseconds a record stays in snapshots.
    pub const WINDOW: u32 = 1000;

    /// A key went down: a press, and a key down until `record_release`.
    pub fn record_press(&mut self, key: u16, time: u32) {
        self.press_count = self.press_count.wrapping_add(1);
        self.presses.push(
            KeyPress {
                id: self.press_count,
                key,
                time,
            },
            time,
            Self::PRESS_LIMIT,
        );

        if !self.key_down.contains(&key) {
            self.key_down.push(key);
        }

        self.is_changed = true;
    }

    pub fn record_release(&mut self, key: u16) {
        if let Some(index) = self.key_down.iter().position(|down| *down == key) {
            self.key_down.remove(index);
            self.is_changed = true;
        }
    }

    /// The terminal lost focus, so it gets no key releases.
    pub fn clear_key_down(&mut self) {
        if !self.key_down.is_empty() {
            self.key_down.clear();
            self.is_changed = true;
        }
    }

    /// For a terminal that reports the keys down instead of each release.
    pub fn set_key_down(&mut self, keys: Vec<u16>) {
        if self.key_down != keys {
            self.key_down = keys;
            self.is_changed = true;
        }
    }

    #[must_use]
    pub fn key_down(&self) -> &[u16] {
        &self.key_down
    }

    /// `kind` is the failed command's variant index.
    pub fn record_failure(&mut self, kind: u32, time: u32) {
        self.failure_count = self.failure_count.wrapping_add(1);
        self.failures.push(
            FailureEntry {
                id: self.failure_count,
                kind,
            },
            time,
            Self::FAILURE_LIMIT,
        );
        self.is_changed = true;
    }

    pub fn record_transaction(&mut self, result: TransactionResult, time: u32) {
        self.transactions
            .push(result, time, Self::TRANSACTION_LIMIT);
        self.is_changed = true;
    }

    pub fn record_truncation(&mut self) {
        self.truncation_count = self.truncation_count.wrapping_add(1);
        self.is_changed = true;
    }

    /// A `user_input` prompt waits for its text: input written now would become that text, so nothing is pushed.
    pub fn show_prompt(&mut self) {
        self.is_prompt_shown = true;
    }

    /// The prompt got its text. Grey Hack emptied the program's input for it, so the next push goes out even without
    /// a change.
    pub fn finish_prompt(&mut self) {
        self.is_prompt_shown = false;
        self.is_changed = true;
    }

    #[must_use]
    pub const fn is_prompt_shown(&self) -> bool {
        self.is_prompt_shown
    }

    /// The snapshot to write to the program's input: when a record or `state` changed since the last snapshot and no
    /// prompt is shown. Records expiring alone change nothing.
    pub fn take_push(&mut self, state: TerminalState, time: u32) -> Option<Response> {
        if self.is_prompt_shown || (!self.is_changed && self.pushed_state == Some(state)) {
            return None;
        }

        Some(self.create_snapshot(state, time))
    }

    /// The snapshot of now, such as the response to `Hello`.
    pub fn create_snapshot(&mut self, state: TerminalState, time: u32) -> Response {
        self.is_changed = false;
        self.pushed_state = Some(state);

        let (presses, is_press_history_truncated) = self.presses.read(time);
        let (failures, is_failure_history_truncated) = self.failures.read(time);
        let (results, is_transaction_history_truncated) = self.transactions.read(time);

        Response::Snapshot {
            version: CommandLine::VERSION,
            time,
            width: state.size.width,
            height: state.size.height,
            text_width: state.text_size.width,
            text_height: state.text_size.height,
            dock: state.dock,
            key_down: self.key_down.clone(),
            key_history: KeyHistory {
                presses,
                is_truncated: is_press_history_truncated,
            },
            failures: FailureHistory {
                failures,
                is_truncated: is_failure_history_truncated,
            },
            transactions: TransactionHistory {
                results,
                is_truncated: is_transaction_history_truncated,
            },
            truncation_count: self.truncation_count,
            memory: state.memory,
        }
    }
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            missing_time: None,
        }
    }
}

impl<T: Clone> History<T> {
    fn push(&mut self, value: T, time: u32, limit: usize) {
        self.entries.push_back((value, time));

        while self.entries.len() > limit {
            if let Some((_, time)) = self.entries.pop_front() {
                self.missing_time = Some(time);
            }
        }
    }

    /// The entries younger than `SnapshotRecorder::WINDOW` at `time`, and whether one of that age is missing.
    fn read(&mut self, time: u32) -> (Vec<T>, bool) {
        let is_recent = |entry_time: u32| time.wrapping_sub(entry_time) < SnapshotRecorder::WINDOW;

        while self
            .entries
            .front()
            .is_some_and(|(_, entry_time)| !is_recent(*entry_time))
        {
            self.entries.pop_front();
        }

        if self.missing_time.is_some_and(|time| !is_recent(time)) {
            self.missing_time = None;
        }

        (
            self.entries
                .iter()
                .map(|(value, _)| value.clone())
                .collect(),
            self.missing_time.is_some(),
        )
    }
}

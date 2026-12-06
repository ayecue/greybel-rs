use std::collections::VecDeque;

use crate::{
    CommandBatch, DockSide, FailureEntry, FailureHistory, KeyHistory, KeyPress, Response,
    TerminalSize, TransactionHistory, TransactionResult,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalState {
    pub size: TerminalSize,
    pub text_size: TerminalSize,
    pub dock: DockSide,
    pub memory: u32,
}

/// Times are milliseconds on the terminal's clock; the message hook records the same events.
#[derive(Debug, Default)]
pub struct SnapshotRecorder {
    presses: History<KeyPress>,
    press_count: u32,
    failures: History<FailureEntry>,
    failure_count: u32,
    transactions: History<TransactionResult>,
    active_keys: Vec<u16>,
    truncation_count: u32,
    is_dirty: bool,
    is_prompt_active: bool,
    snapshot_state: Option<TerminalState>,
}

#[derive(Debug)]
struct History<T> {
    entries: VecDeque<(T, u32)>,
    overflow_time: Option<u32>,
}

impl SnapshotRecorder {
    const FAILURE_LIMIT: usize = 16;
    const PRESS_LIMIT: usize = 64;
    const TRANSACTION_LIMIT: usize = 16;
    /// Milliseconds a record stays in snapshots.
    pub const WINDOW: u32 = 1000;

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

        if !self.active_keys.contains(&key) {
            self.active_keys.push(key);
        }

        self.is_dirty = true;
    }

    pub fn record_release(&mut self, key: u16) {
        if let Some(index) = self.active_keys.iter().position(|active| *active == key) {
            self.active_keys.remove(index);
            self.is_dirty = true;
        }
    }

    pub fn clear_active_keys(&mut self) {
        if !self.active_keys.is_empty() {
            self.active_keys.clear();
            self.is_dirty = true;
        }
    }

    pub fn set_active_keys(&mut self, keys: Vec<u16>) {
        if self.active_keys != keys {
            self.active_keys = keys;
            self.is_dirty = true;
        }
    }

    #[must_use]
    pub fn active_keys(&self) -> &[u16] {
        &self.active_keys
    }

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
        self.is_dirty = true;
    }

    pub fn record_transaction(&mut self, result: TransactionResult, time: u32) {
        self.transactions
            .push(result, time, Self::TRANSACTION_LIMIT);
        self.is_dirty = true;
    }

    pub fn record_truncation(&mut self) {
        self.truncation_count = self.truncation_count.wrapping_add(1);
        self.is_dirty = true;
    }

    /// Grey Hack routes writes during a `user_input` prompt to its text.
    pub fn show_prompt(&mut self) {
        self.is_prompt_active = true;
    }

    /// Grey Hack clears program input when a prompt finishes, so the next snapshot must be pushed.
    pub fn finish_prompt(&mut self) {
        self.is_prompt_active = false;
        self.is_dirty = true;
    }

    #[must_use]
    pub const fn is_prompt_active(&self) -> bool {
        self.is_prompt_active
    }

    pub fn take_push(&mut self, state: TerminalState, time: u32) -> Option<Response> {
        if self.is_prompt_active || (!self.is_dirty && self.snapshot_state == Some(state)) {
            return None;
        }

        Some(self.create_snapshot(state, time))
    }

    pub fn create_snapshot(&mut self, state: TerminalState, time: u32) -> Response {
        self.is_dirty = false;
        self.snapshot_state = Some(state);

        let (presses, is_press_history_incomplete) = self.presses.read(time);
        let (failures, is_failure_history_incomplete) = self.failures.read(time);
        let (results, is_transaction_history_incomplete) = self.transactions.read(time);

        Response::Snapshot {
            version: CommandBatch::VERSION,
            time,
            width: state.size.width,
            height: state.size.height,
            text_width: state.text_size.width,
            text_height: state.text_size.height,
            dock: state.dock,
            active_keys: self.active_keys.clone(),
            key_history: KeyHistory {
                presses,
                is_truncated: is_press_history_incomplete,
            },
            failures: FailureHistory {
                failures,
                is_truncated: is_failure_history_incomplete,
            },
            transactions: TransactionHistory {
                results,
                is_truncated: is_transaction_history_incomplete,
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
            overflow_time: None,
        }
    }
}

impl<T: Clone> History<T> {
    fn push(&mut self, value: T, time: u32, limit: usize) {
        self.entries.push_back((value, time));

        while self.entries.len() > limit {
            if let Some((_, time)) = self.entries.pop_front() {
                self.overflow_time = Some(time);
            }
        }
    }

    fn read(&mut self, time: u32) -> (Vec<T>, bool) {
        let is_recent = |entry_time: u32| time.wrapping_sub(entry_time) < SnapshotRecorder::WINDOW;

        while self
            .entries
            .front()
            .is_some_and(|(_, entry_time)| !is_recent(*entry_time))
        {
            self.entries.pop_front();
        }

        if self.overflow_time.is_some_and(|time| !is_recent(time)) {
            self.overflow_time = None;
        }

        (
            self.entries
                .iter()
                .map(|(value, _)| value.clone())
                .collect(),
            self.overflow_time.is_some(),
        )
    }
}

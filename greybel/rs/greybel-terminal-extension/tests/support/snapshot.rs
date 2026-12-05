use greybel_terminal_extension::{
    DockSide, Response, SnapshotRecorder, TerminalKey, TerminalSize, TerminalState,
    TransactionResult, TransactionStatus,
};
use serde_json::{Value, json};

/// A case of `tests/fixtures/snapshots.json`, which the message hook's tests run too: each step's `result` is the
/// snapshot a `push` step took, projected as `describe` does, or null.
pub struct SnapshotFixture {
    pub name: String,
    steps: Vec<Value>,
}

impl SnapshotFixture {
    pub fn read_all() -> Vec<Self> {
        let cases: Vec<Value> = serde_json::from_str(include_str!("../fixtures/snapshots.json"))
            .expect("valid fixtures");

        cases
            .into_iter()
            .map(|case| Self {
                name: case["name"].as_str().expect("a name").to_owned(),
                steps: case["steps"].as_array().expect("steps").clone(),
            })
            .collect()
    }

    pub fn expected_results(&self) -> Vec<Value> {
        self.steps
            .iter()
            .map(|step| step.get("result").cloned().unwrap_or(Value::Null))
            .collect()
    }

    pub fn run(&self) -> Vec<Value> {
        let mut recorder = SnapshotRecorder::default();
        let mut state = TerminalState {
            size: TerminalSize::new(640, 360),
            text_size: TerminalSize::new(640, 360),
            dock: DockSide::Top,
            memory: 0,
        };

        self.steps
            .iter()
            .map(|step| {
                let time = Self::read_number(step, "time");
                let count = step
                    .get("count")
                    .map_or(1, |_| Self::read_number(step, "count"));

                match step["action"].as_str().expect("an action") {
                    "press" => recorder.record_press(Self::read_key(step), time),
                    "release" => recorder.record_release(Self::read_key(step)),
                    "release_all" => recorder.clear_key_down(),
                    "failure" => {
                        for _ in 0..count {
                            recorder.record_failure(Self::read_number(step, "kind"), time);
                        }
                    }
                    "transaction" => recorder.record_transaction(
                        TransactionResult {
                            transaction: Self::read_number(step, "transaction"),
                            status: TransactionStatus::Applied,
                            received: 0,
                            failures: Vec::new(),
                        },
                        time,
                    ),
                    "truncation" => recorder.record_truncation(),
                    "prompt" => recorder.show_prompt(),
                    "response" => recorder.finish_prompt(),
                    "state" => {
                        let size = TerminalSize::new(
                            Self::read_number(step, "width"),
                            Self::read_number(step, "height"),
                        );

                        state = TerminalState {
                            size,
                            text_size: size,
                            dock: DockSide::Top,
                            memory: Self::read_number(step, "memory"),
                        };
                    }
                    "push" => {
                        return recorder
                            .take_push(state, time)
                            .map_or(Value::Null, |snapshot| Self::describe(&snapshot));
                    }
                    action => panic!("unknown action {action}"),
                }

                Value::Null
            })
            .collect()
    }

    fn describe(snapshot: &Response) -> Value {
        let Response::Snapshot {
            time,
            width,
            height,
            memory,
            key_down,
            key_history,
            failures,
            transactions,
            truncation_count,
            ..
        } = snapshot
        else {
            panic!("a snapshot");
        };

        json!({
            "time": time,
            "width": width,
            "height": height,
            "memory": memory,
            "key_down": key_down.iter().map(|key| Self::describe_key(*key)).collect::<Vec<_>>(),
            "presses": key_history
                .presses
                .iter()
                .map(|press| json!([press.id, Self::describe_key(press.key), press.time]))
                .collect::<Vec<_>>(),
            "is_press_history_truncated": key_history.is_truncated,
            "failures": failures
                .failures
                .iter()
                .map(|failure| json!([failure.id, failure.kind]))
                .collect::<Vec<_>>(),
            "is_failure_history_truncated": failures.is_truncated,
            "transactions": transactions
                .results
                .iter()
                .map(|result| result.transaction)
                .collect::<Vec<_>>(),
            "truncation_count": truncation_count,
        })
    }

    fn describe_key(key: u16) -> String {
        TerminalKey(key).to_text().expect("a key")
    }

    fn read_key(step: &Value) -> u16 {
        TerminalKey::parse(step["key"].as_str().expect("a key"))
            .expect("a key")
            .0
    }

    fn read_number(step: &Value, name: &str) -> u32 {
        step.get(name)
            .and_then(Value::as_u64)
            .map_or(0, |number| u32::try_from(number).expect("a small number"))
    }
}

use greybel_terminal_extension::{CommandLine, Response, TerminalKey};

/// A snapshot's key presses and keys down as `poll_input` returns them, failed command kinds and transaction ids.
#[derive(Debug, PartialEq, Eq)]
pub struct SnapshotView {
    pub presses: Vec<String>,
    pub key_down: Vec<String>,
    pub failures: Vec<u32>,
    pub transactions: Vec<u32>,
}

impl SnapshotView {
    pub fn read(line: &str) -> Self {
        let to_text = |key: u16| TerminalKey(key).to_text().expect("a key code");

        match CommandLine::read_response(line) {
            Some(Ok(Response::Snapshot {
                key_down,
                key_history,
                failures,
                transactions,
                ..
            })) => Self {
                presses: key_history
                    .presses
                    .iter()
                    .map(|press| to_text(press.key))
                    .collect(),
                key_down: key_down.into_iter().map(to_text).collect(),
                failures: failures
                    .failures
                    .iter()
                    .map(|failure| failure.kind)
                    .collect(),
                transactions: transactions
                    .results
                    .iter()
                    .map(|result| result.transaction)
                    .collect(),
            },
            _ => panic!("no snapshot: {line:?}"),
        }
    }
}

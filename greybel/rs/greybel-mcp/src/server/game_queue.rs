use std::rc::Rc;
use std::time::Duration;

use rmcp::model::{CallToolResponse, ContentBlock};
use serde_json::{Map, Value};
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::Instant;

/// Runs measured in-game calls one at a time: Grey Hack runs every program on one interpreter thread, so overlapping
/// runs distort each other's timings.
#[derive(Clone, Default)]
pub struct GameQueue {
    lock: Rc<Mutex<()>>,
}

pub struct GameTurn<'a> {
    _guard: MutexGuard<'a, ()>,
    wait_time: Duration,
}

impl GameQueue {
    const MEASURED_TOOLS: [&str; 3] = ["run", "benchmark", "run_tests"];
    const REPORTED_WAIT: Duration = Duration::from_millis(50);

    pub fn is_queued(tool: &str, arguments: Option<&Map<String, Value>>) -> bool {
        Self::MEASURED_TOOLS.contains(&tool)
            && arguments.and_then(|arguments| arguments.get("in_game")) == Some(&Value::Bool(true))
    }

    pub async fn enter(&self) -> GameTurn<'_> {
        let start = Instant::now();
        let guard = self.lock.lock().await;

        GameTurn {
            _guard: guard,
            wait_time: start.elapsed(),
        }
    }
}

impl GameTurn<'_> {
    pub fn annotate(&self, response: &mut CallToolResponse) {
        if self.wait_time < GameQueue::REPORTED_WAIT {
            return;
        }

        if let CallToolResponse::Complete(result) = response {
            result.content.push(ContentBlock::text(format!(
                "Waited {:.1} s for an earlier in-game call to finish: in-game runs take turns so their timings \
                 don't overlap.",
                self.wait_time.as_secs_f64()
            )));
        }
    }
}

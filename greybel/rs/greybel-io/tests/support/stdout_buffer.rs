use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use greybel_io::{BatchSummary, BufferedStdout, Output, PrintOptions, Screen, Stdout};
use scheduler::{Clock, Sleep};

#[derive(Default)]
pub struct BatchRecorder {
    batches: RefCell<Vec<Vec<Output>>>,
    summaries: RefCell<Vec<BatchSummary>>,
}

impl Screen for BatchRecorder {
    fn show(&self, batch: &[Output]) {
        self.show_batch(batch, BatchSummary::default());
    }

    fn show_batch(&self, batch: &[Output], summary: BatchSummary) {
        self.batches.borrow_mut().push(batch.to_vec());
        self.summaries.borrow_mut().push(summary);
    }
}

#[derive(Clone, Default)]
pub struct ManualClock(Rc<Cell<Duration>>);

impl ManualClock {
    pub fn advance(&self, by: Duration) {
        self.0.set(self.0.get() + by);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        self.0.get()
    }

    fn sleep(&self, _delay: Duration) -> Sleep {
        Sleep::ready()
    }
}

pub fn create_stdout() -> (BufferedStdout<BatchRecorder, ManualClock>, ManualClock) {
    let time = ManualClock::default();

    (
        BufferedStdout::new(BatchRecorder::default(), time.clone()),
        time,
    )
}

pub fn print(stdout: &impl Stdout, text: &str) {
    stdout.print(text, PrintOptions::default());
}

pub fn batches(stdout: &BufferedStdout<BatchRecorder, ManualClock>) -> Vec<Vec<Output>> {
    stdout.screen().batches.borrow().clone()
}

pub fn read_work_times(
    stdout: &BufferedStdout<BatchRecorder, ManualClock>,
) -> Vec<Option<Duration>> {
    stdout
        .screen()
        .summaries
        .borrow()
        .iter()
        .map(|summary| summary.work_time)
        .collect()
}

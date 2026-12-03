use std::cell::{Cell, RefCell};
use std::mem;
use std::time::Duration;

use greybel_terminal_extension::TransactionResult;
use scheduler::Clock;

use crate::batch_summary::BatchSummary;
use crate::screen::Screen;
use crate::stdout::Stdout;
use crate::types::{Output, PrintOptions};

pub const DEFAULT_INTERVAL: Duration = Duration::from_millis(16);
pub const DEFAULT_CAPACITY: usize = 64 * 1024;

#[derive(Debug, Clone, Copy)]
enum WorkSource {
    Clock,
    External(Option<Duration>),
}

pub struct BufferedStdout<S: Screen, W: Clock> {
    screen: S,
    clock: W,
    queue: RefCell<Vec<Output>>,
    queued_bytes: Cell<usize>,
    print_batch_info: Cell<Option<(usize, bool)>>,
    last_batch: Cell<Option<Duration>>,
    work_time: Cell<Duration>,
    work_start: Cell<Option<Duration>>,
    work_source: Cell<WorkSource>,
    interval: Duration,
    capacity: usize,
}

impl<S: Screen, W: Clock> BufferedStdout<S, W> {
    pub fn new(screen: S, clock: W) -> Self {
        let work_start = clock.now();

        Self {
            screen,
            clock,
            queue: RefCell::new(Vec::new()),
            queued_bytes: Cell::new(0),
            print_batch_info: Cell::new(None),
            last_batch: Cell::new(None),
            work_time: Cell::new(Duration::ZERO),
            work_start: Cell::new(Some(work_start)),
            work_source: Cell::new(WorkSource::Clock),
            interval: DEFAULT_INTERVAL,
            capacity: DEFAULT_CAPACITY,
        }
    }

    #[must_use]
    pub fn with_interval(mut self, interval: Duration) -> Self {
        self.interval = interval;

        self
    }

    #[must_use]
    pub fn with_capacity(mut self, capacity: usize) -> Self {
        self.capacity = capacity;

        self
    }

    pub fn screen(&self) -> &S {
        &self.screen
    }

    fn push(&self, output: Output) {
        if let Output::Print { text, .. } = &output {
            self.queued_bytes.set(self.queued_bytes.get() + text.len());
        }

        self.queue.borrow_mut().push(output);
        if self.queued_bytes.get() >= self.capacity || self.is_due() {
            self.flush();
        }
    }

    fn take_work_time(&self) -> Duration {
        let now = self.clock.now();
        let open_work_time = self
            .work_start
            .get()
            .map_or(Duration::ZERO, |start| now.saturating_sub(start));

        if self.work_start.get().is_some() {
            self.work_start.set(Some(now));
        }

        self.work_time.take() + open_work_time
    }

    fn is_due(&self) -> bool {
        self.last_batch
            .get()
            .is_none_or(|at| self.clock.now().saturating_sub(at) >= self.interval)
    }
}

impl<S: Screen + Default, W: Clock + Default> Default for BufferedStdout<S, W> {
    fn default() -> Self {
        Self::new(S::default(), W::default())
    }
}

impl<S: Screen, W: Clock> Stdout for BufferedStdout<S, W> {
    fn print(&self, text: &str, options: PrintOptions) {
        self.push(Output::Print {
            text: text.to_owned(),
            options,
        });
    }

    fn print_batch(&self, lines: &[String], is_replacement: bool) {
        if is_replacement {
            self.clear();
        }

        self.print_batch_info
            .set(Some((lines.len(), is_replacement)));
        self.push(Output::Print {
            text: lines.join("\n"),
            options: PrintOptions::default(),
        });
        self.flush();
    }

    /// Output queued for less than the interval would never show and is dropped; older output is shown first, as
    /// a screen drawing every interval would have. The clear waits for the output after it, so a screen never shows
    /// the empty terminal between them.
    fn clear(&self) {
        if self.is_due() {
            self.flush();
        } else {
            self.queue.borrow_mut().clear();
            self.queued_bytes.set(0);
        }

        self.queue.borrow_mut().push(Output::Clear);
    }

    fn flush(&self) {
        let batch = mem::take(&mut *self.queue.borrow_mut());

        if batch.is_empty() {
            return;
        }

        self.queued_bytes.set(0);

        let (prints, is_replacement) = self
            .print_batch_info
            .take()
            .map_or((None, None), |(prints, is_replacement)| {
                (Some(prints), Some(is_replacement))
            });

        self.screen.show_batch(
            &batch,
            BatchSummary {
                prints,
                is_replacement,
                work_time: match self.work_source.get() {
                    WorkSource::Clock => Some(self.take_work_time()),
                    WorkSource::External(work) => {
                        self.work_source.set(WorkSource::External(None));

                        work
                    }
                },
            },
        );
        self.last_batch.set(Some(self.clock.now()));
    }

    fn flush_if_due(&self) {
        if self.is_due() {
            self.flush();
        }
    }

    fn report_output_limit(&self, excess_units: usize) {
        self.screen.report_output_limit(excess_units);
    }

    /// Shows the queued output first, so the regrouped print is the next one the screen shows.
    fn report_regrouped_text(&self, original: &str) {
        self.flush();
        self.screen.report_regrouped_text(original);
    }

    fn report_transaction(&self, result: &TransactionResult) {
        self.screen.report_transaction(result);
    }

    fn has_output_batch(&self) -> bool {
        self.last_batch.get().is_some()
    }

    fn start_wait(&self) {
        if let Some(start) = self.work_start.take() {
            self.work_time
                .set(self.work_time.get() + self.clock.now().saturating_sub(start));
        }
    }

    fn finish_wait(&self) {
        if self.work_start.get().is_none() {
            self.work_start.set(Some(self.clock.now()));
        }
    }

    fn use_external_work(&self) {
        self.work_source.set(WorkSource::External(None));
    }

    fn report_work(&self, work: Duration) {
        if let WorkSource::External(total) = self.work_source.get() {
            self.work_source
                .set(WorkSource::External(Some(total.unwrap_or_default() + work)));
        }
    }
}

impl<S: Screen, W: Clock> Drop for BufferedStdout<S, W> {
    fn drop(&mut self) {
        self.flush();
    }
}

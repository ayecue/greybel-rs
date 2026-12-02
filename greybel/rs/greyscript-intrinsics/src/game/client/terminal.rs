use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use greybel_interpreter::{Clock, FromVm, PrintOptions, Stdout, Vm};

use super::game::Game;

const SEND_INTERVAL: Duration = Duration::from_millis(200);
const MAX_CHARACTERS: usize = 160_000;

pub struct TerminalOutput {
    stdout: Rc<dyn Stdout>,
    clock: Rc<dyn Clock>,
    batch: RefCell<Batch>,
}

struct Batch {
    lines: Vec<String>,
    is_replacement: bool,
    last_send: Duration,
}

impl TerminalOutput {
    #[must_use]
    pub fn new(stdout: Rc<dyn Stdout>, clock: Rc<dyn Clock>) -> Self {
        let last_send = clock.now();

        Self {
            stdout,
            clock,
            batch: RefCell::new(Batch {
                lines: Vec::new(),
                is_replacement: false,
                last_send,
            }),
        }
    }

    pub fn send(&self) {
        let mut batch = self.batch.borrow_mut();

        if batch.lines.is_empty() {
            return;
        }

        let lines = std::mem::take(&mut batch.lines);
        let is_replacement = batch.is_replacement;

        batch.is_replacement = false;
        drop(batch);

        self.stdout.print_batch(&lines, is_replacement);
    }

    fn send_on_time(&self) {
        let now = self.clock.now();
        let is_due = now.saturating_sub(self.batch.borrow().last_send) > SEND_INTERVAL;

        if is_due {
            self.send();
            self.batch.borrow_mut().last_send = now;
        }
    }
}

impl Stdout for TerminalOutput {
    fn print(&self, text: &str, options: PrintOptions) {
        self.send_on_time();

        if options.replace && !self.batch.borrow().is_replacement {
            self.send();
            self.batch.borrow_mut().is_replacement = true;
        }

        let mut batch = self.batch.borrow_mut();

        batch.lines.push(text.to_owned());

        let mut characters: usize = batch
            .lines
            .iter()
            .map(|line| line.encode_utf16().count())
            .sum();
        let total = characters;

        while characters > MAX_CHARACTERS && !batch.lines.is_empty() {
            let excess = characters - MAX_CHARACTERS;
            let first = &mut batch.lines[0];
            let length = first.encode_utf16().count();

            if length > excess {
                let mut units = 0;
                let cut = first
                    .char_indices()
                    .find_map(|(index, character)| {
                        let start = units;

                        units += character.len_utf16();

                        (start >= excess).then_some((index, start))
                    })
                    .unwrap_or((first.len(), length));

                first.drain(..cut.0);
                characters -= cut.1;
            } else {
                characters -= length;
                batch.lines.remove(0);
            }
        }

        drop(batch);

        let excess_units = total - characters;

        if excess_units > 0 {
            self.stdout.report_output_limit(excess_units);
        }
    }

    fn clear(&self) {
        self.batch.borrow_mut().lines.clear();
        self.stdout.clear();
    }

    fn flush(&self) {
        self.stdout.flush();
    }

    fn flush_if_due(&self) {
        self.send_on_time();
        self.stdout.flush_if_due();
    }

    fn has_shown_output(&self) -> bool {
        self.stdout.has_shown_output()
    }

    fn start_wait(&self) {
        self.stdout.start_wait();
    }

    fn finish_wait(&self) {
        self.stdout.finish_wait();
    }

    fn use_reported_work(&self) {
        self.stdout.use_reported_work();
    }

    fn report_work(&self, work: std::time::Duration) {
        self.stdout.report_work(work);
    }
}

pub(crate) struct Terminal {
    output: Option<Rc<TerminalOutput>>,
    screen: Rc<dyn Stdout>,
}

impl Terminal {
    pub(crate) fn send(&self) {
        if let Some(output) = &self.output {
            output.send();
        }
    }

    pub(crate) fn show(&self, text: &str) {
        self.screen.print(text, PrintOptions::default());
    }
}

impl FromVm for Terminal {
    fn from_vm(vm: &Vm) -> Self {
        let output = vm.host_data::<Game>().map(|game| Rc::clone(&game.output));
        let screen = output.as_ref().map_or_else(
            || Rc::clone(vm.stdout()),
            |output| Rc::clone(&output.stdout),
        );

        Self { output, screen }
    }
}

pub(crate) fn send_output(vm: &Vm) {
    Terminal::from_vm(vm).send();
}

#[cfg(test)]
#[path = "tests/terminal.rs"]
mod tests;

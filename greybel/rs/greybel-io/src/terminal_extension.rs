use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use greybel_terminal_extension::{
    CanvasLayer, Command, CommandLine, Failure, Response, SnapshotRecorder, TerminalKey,
    TerminalSize, TerminalState, TransactionBuffer, TransactionResult, TransactionStep,
};
use scheduler::Clock;

use crate::{BatchSummary, Echo, InputFuture, Io, Key, KeyPoll, PrintOptions, Stdin, Stdout};

/// Greybel's terminal extension in the simulator, as the message hook runs it in Grey Hack: printed lines draw and
/// control the terminal, a `user_input` prompt with a request line gets its response without being shown, and from
/// `Hello` until a prompt without a request `poll_input` reads the newest snapshot. A transaction's commands wait here
/// until its `Commit`; the screen gets them together, followed by the `Commit`.
pub struct TerminalExtension {
    size: Cell<TerminalSize>,
    canvas: RefCell<CanvasLayer>,
    transactions: RefCell<TransactionBuffer>,
    /// Results of transactions that ended while no output passed, for `Stdout::report_transaction`.
    ended_transactions: RefCell<Vec<TransactionResult>>,
    recorder: RefCell<SnapshotRecorder>,
    is_registered: Cell<bool>,
    /// The newest snapshot in the program's input, which every `poll_input` returns until the next one, as Grey Hack's
    /// input does; a prompt empties it.
    snapshot: RefCell<String>,
    /// The screen the commands of a transaction that a request commits go to.
    screen: RefCell<Option<Rc<dyn Stdout>>>,
    clock: Rc<dyn Clock>,
}

/// A printed text with the commands a transaction collects taken out.
struct RegroupedText {
    text: String,
    is_changed: bool,
}

struct ExtensionStdout {
    inner: Rc<dyn Stdout>,
    extension: Rc<TerminalExtension>,
}

struct ExtensionStdin {
    inner: Rc<dyn Stdin>,
    extension: Rc<TerminalExtension>,
}

impl TerminalExtension {
    const MISSING_REQUEST: &str = "the prompt's line has no request";

    #[must_use]
    pub fn attach(io: Io, size: TerminalSize, clock: Rc<dyn Clock>) -> Io {
        Self::new(size, clock).wrap(io)
    }

    #[must_use]
    pub fn new(size: TerminalSize, clock: Rc<dyn Clock>) -> Rc<Self> {
        Rc::new(Self {
            size: Cell::new(size),
            canvas: RefCell::default(),
            transactions: RefCell::default(),
            ended_transactions: RefCell::default(),
            recorder: RefCell::default(),
            is_registered: Cell::new(false),
            snapshot: RefCell::default(),
            screen: RefCell::default(),
            clock,
        })
    }

    #[must_use]
    pub fn wrap(self: Rc<Self>, io: Io) -> Io {
        let extension = self;

        *extension.screen.borrow_mut() = Some(Rc::clone(&io.stdout));

        Io {
            stdout: Rc::new(ExtensionStdout {
                inner: io.stdout,
                extension: Rc::clone(&extension),
            }),
            stdin: Rc::new(ExtensionStdin {
                inner: io.stdin,
                extension,
            }),
        }
    }

    pub fn resize(&self, size: TerminalSize) {
        self.size.set(size);
    }

    /// Runs the commands of `text` and takes out those a transaction collects.
    fn regroup(&self, text: &str) -> RegroupedText {
        let mut lines = Vec::new();
        let mut is_changed = false;

        for line in text.split('\n') {
            match CommandLine::read_commands(line) {
                Some(commands) => match self.regroup_line(commands) {
                    Some(replacement) => {
                        lines.extend(replacement);
                        is_changed = true;
                    }
                    None => lines.push(line.to_owned()),
                },
                None => lines.push(line.to_owned()),
            }
        }

        RegroupedText {
            text: if is_changed {
                lines.join("\n")
            } else {
                text.to_owned()
            },
            is_changed,
        }
    }

    /// `None` when the line is printed as it is: no transaction is open and it begins or commits none.
    fn regroup_line(
        &self,
        commands: Vec<Result<Command, greybel_terminal_extension::CommandError>>,
    ) -> Option<Vec<String>> {
        let has_transaction = self.transactions.borrow().is_open()
            || commands
                .iter()
                .flatten()
                .any(|command| matches!(command, Command::Begin { .. } | Command::Commit { .. }));

        if !has_transaction {
            for command in commands.iter().flatten() {
                self.run(command);
            }

            return None;
        }

        let mut output_commands = Vec::new();
        let mut failures = Vec::new();

        for (index, command) in commands.into_iter().enumerate() {
            match command {
                Ok(command) => {
                    self.receive(command, &mut output_commands);
                }
                Err(error) => failures.push(CommandLine::describe_failure(index, None, &error)),
            }
        }

        Some(
            std::iter::once(CommandLine::write_commands(&output_commands))
                .chain(failures)
                .collect(),
        )
    }

    /// Passes `command` through the open transaction into `output_commands`, the commands the screen gets; the result
    /// of a transaction that ended with it.
    fn receive(
        &self,
        command: Command,
        output_commands: &mut Vec<Command>,
    ) -> Option<TransactionResult> {
        self.expire_transaction();

        let memory = self.canvas.borrow().memory();
        let step =
            self.transactions
                .borrow_mut()
                .receive(command.clone(), self.clock.now(), memory);

        match step {
            TransactionStep::Execute(command) => {
                self.run(&command);
                output_commands.push(command);

                None
            }
            TransactionStep::Collect => {
                if matches!(command, Command::Begin { .. }) {
                    output_commands.push(command);
                }

                None
            }
            TransactionStep::Apply {
                commands,
                mut result,
            } => {
                for batch_command in commands {
                    if !self.run(&batch_command) {
                        result.failures.push(Failure {
                            kind: batch_command.index(),
                        });
                    }

                    output_commands.push(batch_command);
                }

                output_commands.push(command);
                self.report(result.clone());

                Some(result)
            }
            TransactionStep::Report(result) => {
                if matches!(command, Command::Begin { .. } | Command::Commit { .. }) {
                    output_commands.push(command);
                }

                self.report(result.clone());

                Some(result)
            }
        }
    }

    fn expire_transaction(&self) {
        let result = self.transactions.borrow_mut().expire(self.clock.now());

        if let Some(result) = result {
            self.report(result);
        }
    }

    fn report(&self, result: TransactionResult) {
        self.recorder
            .borrow_mut()
            .record_transaction(result.clone(), self.read_time());
        self.ended_transactions.borrow_mut().push(result);
    }

    /// False when the command failed. Requests in printed lines get no response.
    fn run(&self, command: &Command) -> bool {
        if let Command::Resize { width, height } = *command {
            self.size.set(TerminalSize::new(width, height));

            return true;
        }

        if command.is_request() {
            return true;
        }

        let is_applied = self.canvas.borrow_mut().apply(command).is_ok();

        if !is_applied {
            self.recorder
                .borrow_mut()
                .record_failure(command.index(), self.read_time());
        }

        is_applied
    }

    /// Runs a request line and returns its response line.
    fn respond(&self, line: &str) -> String {
        let commands = CommandLine::read_commands(line).unwrap_or_default();
        let mut response = None;
        let mut output_commands = Vec::new();

        for (index, command) in commands.into_iter().enumerate() {
            let command = match command {
                Ok(command) => command,
                Err(error) => {
                    response = Some(Response::Error {
                        message: CommandLine::describe_failure(index, None, &error),
                    });

                    break;
                }
            };

            match command {
                Command::Hello { .. } => {
                    self.is_registered.set(true);
                    response = Some(
                        self.recorder
                            .borrow_mut()
                            .create_snapshot(self.read_state(), self.read_time()),
                    );
                }
                Command::Size { request } => {
                    let size = self.size.get();

                    response = Some(Response::Size {
                        request,
                        width: size.width,
                        height: size.height,
                    });
                }
                Command::TextSize { request } => {
                    let size = self.canvas.borrow().text_size(self.size.get());

                    response = Some(Response::Size {
                        request,
                        width: size.width,
                        height: size.height,
                    });
                }
                command => {
                    let is_commit = matches!(command, Command::Commit { .. });
                    let result = self.receive(command, &mut output_commands);

                    if let Some(result) = result.filter(|_| is_commit) {
                        response = Some(Response::Transaction { result });
                    }
                }
            }
        }

        if let Some(screen) = self.screen.borrow().as_ref() {
            if !output_commands.is_empty() {
                screen.print(
                    &CommandLine::write_commands(&output_commands),
                    PrintOptions::default(),
                );
            }

            for result in self.take_ended_transactions() {
                screen.report_transaction(&result);
            }
        }

        CommandLine::write_response(&response.unwrap_or_else(|| Response::Error {
            message: Self::MISSING_REQUEST.to_owned(),
        }))
    }

    /// The prompt's response when it carries a request. Grey Hack empties the program's input for every prompt; one
    /// without a request ends the snapshots.
    fn respond_to_prompt(&self, prompt: &str) -> Option<String> {
        self.snapshot.borrow_mut().clear();

        let Some(line) = CommandLine::find_prompt_line(prompt) else {
            self.is_registered.set(false);
            self.recorder.borrow_mut().clear_key_down();

            return None;
        };

        self.recorder.borrow_mut().show_prompt();

        let response = self.respond(line);

        self.recorder.borrow_mut().finish_prompt();

        Some(response)
    }

    /// Records the keys of `poll` and returns the program's input: a new snapshot when anything changed.
    fn read_snapshot(&self, poll: &KeyPoll) -> String {
        self.expire_transaction();

        let time = self.read_time();
        let mut recorder = self.recorder.borrow_mut();

        for key in poll.presses.iter().filter_map(|key| Self::to_code(*key)) {
            recorder.record_press(key, time);
        }

        recorder.set_key_down(
            poll.pressed_keys
                .iter()
                .filter_map(|key| Self::to_code(*key))
                .collect(),
        );

        if let Some(snapshot) = recorder.take_push(self.read_state(), time) {
            *self.snapshot.borrow_mut() = CommandLine::write_response(&snapshot);
        }

        self.snapshot.borrow().clone()
    }

    fn read_state(&self) -> TerminalState {
        let canvas = self.canvas.borrow();
        let size = self.size.get();

        TerminalState {
            size,
            text_size: canvas.text_size(size),
            dock: canvas.dock(),
            memory: u32::try_from(canvas.memory()).unwrap_or(u32::MAX),
        }
    }

    /// Milliseconds on the simulator's clock.
    fn read_time(&self) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "snapshot times wrap after 49 days, as the message hook's do"
        )]
        let time = self.clock.now().as_millis() as u32;

        time
    }

    /// The key code of `key`, as `poll_input` names it; `None` for a modifier.
    fn to_code(key: Key) -> Option<u16> {
        let name = match key {
            Key::Char(character) => {
                return TerminalKey::parse(&character.to_string()).map(|key| key.0);
            }
            Key::Enter => "Enter",
            Key::Escape => "Escape",
            Key::Tab => "Tab",
            Key::Backspace => "Backspace",
            Key::Delete => "Delete",
            Key::Insert => "Insert",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "PageUp",
            Key::PageDown => "PageDown",
            Key::Up => "UpArrow",
            Key::Down => "DownArrow",
            Key::Left => "LeftArrow",
            Key::Right => "RightArrow",
            Key::F(number) => return TerminalKey::parse(&format!("F{number}")).map(|key| key.0),
            Key::Shift(_) | Key::Control(_) | Key::Alt(_) => return None,
        };

        TerminalKey::parse(name).map(|key| key.0)
    }

    fn take_ended_transactions(&self) -> Vec<TransactionResult> {
        std::mem::take(&mut *self.ended_transactions.borrow_mut())
    }
}

impl ExtensionStdout {
    fn report_ended_transactions(&self) {
        for result in self.extension.take_ended_transactions() {
            self.inner.report_transaction(&result);
        }
    }
}

impl Stdout for ExtensionStdout {
    fn print(&self, text: &str, options: PrintOptions) {
        let output = self.extension.regroup(text);

        self.report_ended_transactions();

        if output.is_changed {
            self.inner.report_regrouped_text(text);
        }

        self.inner.print(&output.text, options);
    }

    fn print_batch(&self, lines: &[String], is_replacement: bool) {
        let outputs: Vec<RegroupedText> = lines
            .iter()
            .map(|line| self.extension.regroup(line))
            .collect();

        self.report_ended_transactions();

        if outputs.iter().any(|line| line.is_changed) {
            self.inner.report_regrouped_text(&lines.join("\n"));
            self.inner.print_batch(
                &outputs
                    .into_iter()
                    .map(|line| line.text)
                    .collect::<Vec<_>>(),
                is_replacement,
            );

            return;
        }

        self.inner.print_batch(lines, is_replacement);
    }

    fn clear(&self) {
        self.inner.clear();
    }

    fn flush(&self) {
        self.inner.flush();
    }

    fn flush_if_due(&self) {
        self.inner.flush_if_due();
    }

    fn has_output_batch(&self) -> bool {
        self.inner.has_output_batch()
    }

    fn report_output_batch(&self, summary: BatchSummary) {
        self.inner.report_output_batch(summary);
    }

    fn start_wait(&self) {
        self.inner.start_wait();
    }

    fn finish_wait(&self) {
        self.inner.finish_wait();
    }

    fn use_external_work(&self) {
        self.inner.use_external_work();
    }

    fn report_work(&self, work: Duration) {
        self.inner.report_work(work);
    }

    fn report_output_limit(&self, excess_units: usize) {
        if excess_units > 0 {
            self.extension.recorder.borrow_mut().record_truncation();
        }

        self.inner.report_output_limit(excess_units);
    }

    fn report_regrouped_text(&self, original: &str) {
        self.inner.report_regrouped_text(original);
    }

    fn report_transaction(&self, result: &TransactionResult) {
        self.inner.report_transaction(result);
    }
}

impl Stdin for ExtensionStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.inner.read_line(prompt, echo)
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.inner.read_key(prompt)
    }

    fn try_read_key(&self, prompt: &str) -> InputFuture<Option<Key>> {
        self.extension.expire_transaction();

        self.inner.try_read_key(prompt)
    }

    fn try_read_keys(&self, prompt: &str) -> InputFuture<KeyPoll> {
        self.extension.expire_transaction();

        self.inner.try_read_keys(prompt)
    }

    fn respond_to_prompt(&self, prompt: &str) -> Option<String> {
        self.extension.respond_to_prompt(prompt)
    }

    fn read_snapshot(&self) -> Option<InputFuture<String>> {
        if !self.extension.is_registered.get() {
            return None;
        }

        let poll = self.inner.try_read_keys("");
        let extension = Rc::clone(&self.extension);

        Some(Box::pin(async move {
            let poll = poll.await?;

            Ok(extension.read_snapshot(&poll))
        }))
    }
}

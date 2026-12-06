use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use greybel_terminal_extension::{
    Command, CommandBatch, Failure, Response, SceneModel, SnapshotRecorder, TerminalKey,
    TerminalSize, TerminalState, TransactionBuffer, TransactionResult, TransactionStep,
};
use scheduler::Clock;

use crate::{BatchSummary, Echo, InputFuture, Io, Key, KeyPoll, PrintOptions, Stdin, Stdout};

pub struct TerminalExtension {
    size: Cell<TerminalSize>,
    scene: RefCell<SceneModel>,
    transactions: RefCell<TransactionBuffer>,
    transaction_results: RefCell<Vec<TransactionResult>>,
    recorder: RefCell<SnapshotRecorder>,
    is_active: Cell<bool>,
    snapshot: RefCell<String>,
    screen: RefCell<Option<Rc<dyn Stdout>>>,
    clock: Rc<dyn Clock>,
}

struct TextRevision {
    text: String,
    is_dirty: bool,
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
            scene: RefCell::default(),
            transactions: RefCell::default(),
            transaction_results: RefCell::default(),
            recorder: RefCell::default(),
            is_active: Cell::new(false),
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

    fn regroup(&self, text: &str) -> TextRevision {
        let mut lines = Vec::new();
        let mut is_dirty = false;

        for line in text.split('\n') {
            match CommandBatch::read_commands(line) {
                Some(commands) => match self.regroup_line(commands) {
                    Some(replacement) => {
                        lines.extend(replacement);
                        is_dirty = true;
                    }
                    None => lines.push(line.to_owned()),
                },
                None => lines.push(line.to_owned()),
            }
        }

        TextRevision {
            text: if is_dirty {
                lines.join("\n")
            } else {
                text.to_owned()
            },
            is_dirty,
        }
    }

    fn regroup_line(
        &self,
        commands: Vec<Result<Command, greybel_terminal_extension::BatchError>>,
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
                Err(error) => failures.push(CommandBatch::describe_read_failure(index, &error)),
            }
        }

        Some(
            std::iter::once(CommandBatch::write_commands(&output_commands))
                .chain(failures)
                .collect(),
        )
    }

    fn receive(
        &self,
        command: Command,
        output_commands: &mut Vec<Command>,
    ) -> Option<TransactionResult> {
        self.expire_transaction();

        let memory = self.scene.borrow().memory();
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
        self.transaction_results.borrow_mut().push(result);
    }

    fn run(&self, command: &Command) -> bool {
        if let Command::Resize { width, height } = *command {
            self.size.set(TerminalSize::new(width, height));

            return true;
        }

        if command.is_request() {
            // Printed requests do not receive responses.
            return true;
        }

        let is_applied = self.scene.borrow_mut().apply(command).is_ok();

        if !is_applied {
            self.recorder
                .borrow_mut()
                .record_failure(command.index(), self.read_time());
        }

        is_applied
    }

    fn respond(&self, line: &str) -> String {
        let commands = CommandBatch::read_commands(line).unwrap_or_default();
        let mut response = None;
        let mut output_commands = Vec::new();

        for (index, command) in commands.into_iter().enumerate() {
            let command = match command {
                Ok(command) => command,
                Err(error) => {
                    response = Some(Response::Error {
                        message: CommandBatch::describe_read_failure(index, &error),
                    });

                    break;
                }
            };

            match command {
                Command::Hello { .. } => {
                    self.is_active.set(true);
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
                    let size = self.scene.borrow().text_size(self.size.get());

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
                    &CommandBatch::write_commands(&output_commands),
                    PrintOptions::default(),
                );
            }

            for result in self.take_transaction_results() {
                screen.report_transaction(&result);
            }
        }

        CommandBatch::write_response(&response.unwrap_or_else(|| Response::Error {
            message: Self::MISSING_REQUEST.to_owned(),
        }))
    }

    fn respond_to_prompt(&self, prompt: &str) -> Option<String> {
        // Grey Hack clears program input for every prompt.
        self.snapshot.borrow_mut().clear();

        let Some(line) = CommandBatch::find_prompt_line(prompt) else {
            self.is_active.set(false);
            self.recorder.borrow_mut().clear_active_keys();

            return None;
        };

        self.recorder.borrow_mut().show_prompt();

        let response = self.respond(line);

        self.recorder.borrow_mut().finish_prompt();

        Some(response)
    }

    fn read_snapshot(&self, poll: &KeyPoll) -> String {
        self.expire_transaction();

        let time = self.read_time();
        let mut recorder = self.recorder.borrow_mut();

        for key in poll.presses.iter().filter_map(|key| Self::to_code(*key)) {
            recorder.record_press(key, time);
        }

        recorder.set_active_keys(
            poll.active_keys
                .iter()
                .filter_map(|key| Self::to_code(*key))
                .collect(),
        );

        if let Some(snapshot) = recorder.take_push(self.read_state(), time) {
            *self.snapshot.borrow_mut() = CommandBatch::write_response(&snapshot);
        }

        self.snapshot.borrow().clone()
    }

    fn read_state(&self) -> TerminalState {
        let scene = self.scene.borrow();
        let size = self.size.get();

        TerminalState {
            size,
            text_size: scene.text_size(size),
            dock: scene.dock(),
            memory: u32::try_from(scene.memory()).unwrap_or(u32::MAX),
        }
    }

    fn read_time(&self) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "snapshot times wrap after 49 days, as the message hook's do"
        )]
        let time = self.clock.now().as_millis() as u32;

        time
    }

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

    fn take_transaction_results(&self) -> Vec<TransactionResult> {
        std::mem::take(&mut *self.transaction_results.borrow_mut())
    }
}

impl ExtensionStdout {
    fn report_transaction_results(&self) {
        for result in self.extension.take_transaction_results() {
            self.inner.report_transaction(&result);
        }
    }
}

impl Stdout for ExtensionStdout {
    fn print(&self, text: &str, options: PrintOptions) {
        let output = self.extension.regroup(text);

        self.report_transaction_results();

        if output.is_dirty {
            self.inner.report_text_revision(text);
        }

        self.inner.print(&output.text, options);
    }

    fn print_batch(&self, lines: &[String], is_replacement: bool) {
        let outputs: Vec<TextRevision> = lines
            .iter()
            .map(|line| self.extension.regroup(line))
            .collect();

        self.report_transaction_results();

        if outputs.iter().any(|line| line.is_dirty) {
            self.inner.report_text_revision(&lines.join("\n"));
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

    fn report_text_revision(&self, original: &str) {
        self.inner.report_text_revision(original);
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
        if !self.extension.is_active.get() {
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

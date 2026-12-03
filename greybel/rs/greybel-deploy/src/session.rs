use std::collections::VecDeque;
use std::fmt::Write as _;

use md5::{Digest, Md5};

use crate::line::{DeployLine, EncodedCommand, LineError};
use crate::plan::DeployPlan;
use crate::report::DeployReport;
use crate::schema::{AssetHash, Command, Response};
use crate::script::DeployScript;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DeployError {
    #[error(transparent)]
    Line(#[from] LineError),
    #[error(
        "the deploy script sent {response_count} responses to a batch of {command_count} commands"
    )]
    ResponseCount {
        command_count: usize,
        response_count: usize,
    },
    #[error("{action} failed: {message}")]
    Command { action: String, message: String },
    #[error("the deploy session is over")]
    End,
    #[error("the deploy script stopped before its end")]
    Interruption,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Start,
    Write,
    /// After a failure: the temporary folder is deleted and the script ends.
    Close,
    End,
}

/// The commands of a deploy session, without the transport: each prompt of the deploy script goes to
/// [`Self::respond`], which returns the script's input.
#[derive(Debug)]
pub struct DeploySession {
    plan: DeployPlan,
    stage: Stage,
    batches: VecDeque<Vec<EncodedCommand>>,
    parts: VecDeque<String>,
    /// The commands of the last batch, which the next prompt has the responses of.
    batch: Vec<Command>,
    report: DeployReport,
    /// The files the session writes, known once the assets are checked.
    write_total: u32,
    failure: Option<DeployError>,
}

impl DeploySession {
    #[must_use]
    pub fn new(plan: DeployPlan) -> Self {
        Self {
            plan,
            stage: Stage::Start,
            batches: VecDeque::new(),
            parts: VecDeque::new(),
            batch: Vec::new(),
            report: DeployReport::default(),
            write_total: 0,
            failure: None,
        }
    }

    /// The deploy script that runs the session's commands.
    #[must_use]
    pub fn script(&self) -> String {
        DeployScript::render(self.plan.temporary_folder.as_deref().unwrap_or(""))
    }

    /// The files the session writes, assets included; 0 until the assets are checked.
    #[must_use]
    pub fn write_total(&self) -> u32 {
        self.write_total
    }

    /// Whether the script ends after the input of the last [`Self::respond`].
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.stage == Stage::End
    }

    /// The input for the deploy script's prompt.
    pub fn respond(&mut self, prompt: &str) -> Result<String, DeployError> {
        match self.stage {
            Stage::End => Err(DeployError::End),
            Stage::Start => {
                self.stage = Stage::Write;
                self.queue_start();

                Ok(self.send_batch())
            }
            Stage::Write | Stage::Close => Ok(match self.parts.pop_front() {
                Some(part) => part,
                None => self.read_responses(prompt),
            }),
        }
    }

    /// The report of an ended session, or its first failure.
    pub fn into_report(self) -> Result<DeployReport, DeployError> {
        match self.failure {
            Some(failure) => Err(failure),
            None if self.stage == Stage::End => Ok(self.report),
            None => Err(DeployError::Interruption),
        }
    }

    /// The MD5 of `content` as Grey Hack's `md5` writes it.
    #[must_use]
    pub fn hash(content: &str) -> String {
        Md5::digest(content.as_bytes())
            .iter()
            .fold(String::with_capacity(32), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");

                text
            })
    }

    /// The first batch: the check of the assets alone, since the writes depend on its response, or else the writes.
    fn queue_start(&mut self) {
        let Some(assets) = self
            .plan
            .assets
            .as_ref()
            .filter(|assets| !assets.files.is_empty())
        else {
            self.queue_writes(&[]);

            return;
        };
        let command = Command::Check {
            folder: assets.ingame_folder.clone(),
            files: assets
                .files
                .iter()
                .map(|file| AssetHash {
                    path: file.path.clone(),
                    md5: Self::hash(&file.content),
                })
                .collect(),
        };

        self.batches.push_back(vec![EncodedCommand::new(command)]);
    }

    /// Applies the responses in `prompt` to the last batch and returns the next batch's first input.
    fn read_responses(&mut self, prompt: &str) -> String {
        let batch = std::mem::take(&mut self.batch);
        let responses = match DeployLine::read::<Response>(prompt) {
            Ok(responses) if responses.len() == batch.len() => responses,
            Ok(responses) => {
                let failure = match responses.as_slice() {
                    [Response::Failed { message }] => DeployError::Command {
                        action: "Reading the command line".to_owned(),
                        message: message.clone(),
                    },
                    _ => DeployError::ResponseCount {
                        command_count: batch.len(),
                        response_count: responses.len(),
                    },
                };

                return self.close(failure);
            }
            Err(error) => return self.close(error.into()),
        };
        let mut is_finished = false;
        let mut failure = None;

        for (command, response) in batch.iter().zip(responses) {
            match response {
                Response::Checked { changed, deleted } => {
                    if let Command::Check { files, .. } = command {
                        self.report.match_count +=
                            Self::count(files.len()).saturating_sub(Self::count(changed.len()));
                    }

                    self.report.deletions.extend(deleted);
                    self.queue_writes(&changed);
                }
                Response::Written => self.report.write_count += 1,
                Response::Compiled { path } => self.report.programs.push(path),
                Response::Cleaned | Response::Skipped => {}
                Response::Finished => is_finished = true,
                Response::Failed { message } => {
                    failure = Some(DeployError::Command {
                        action: Self::describe(command),
                        message,
                    });
                }
            }
        }

        if is_finished {
            self.stage = Stage::End;

            return String::new();
        }

        if let Some(failure) = failure {
            return self.close(failure);
        }

        if self.batches.is_empty() {
            self.batches
                .push_back(vec![EncodedCommand::new(Command::Finish {
                    folder: String::new(),
                })]);
        }

        self.send_batch()
    }

    /// The writes of the assets at `indexes` in the plan's assets, and of the files, then the compilation,
    /// the deletion of the temporary folder and the end.
    fn queue_writes(&mut self, indexes: &[u32]) {
        let mut commands = Vec::new();
        let folder = match &self.plan.assets {
            Some(assets) => {
                for index in indexes {
                    if let Some(file) = usize::try_from(*index)
                        .ok()
                        .and_then(|index| assets.files.get(index))
                    {
                        commands.push(Command::Write {
                            path: assets.ingame_path(file),
                            content: file.content.clone(),
                            is_temporary: false,
                        });
                    }
                }

                assets.ingame_folder.clone()
            }
            None => String::new(),
        };

        for file in &self.plan.files {
            commands.push(Command::Write {
                path: file.path.clone(),
                content: file.content.clone(),
                is_temporary: file.is_temporary,
            });
        }

        if let Some(compilation) = &self.plan.compilation {
            for entry in &compilation.entries {
                commands.push(Command::Compile {
                    entry: entry.clone(),
                    destination: compilation.destination.clone(),
                    allow_import: compilation.allow_import,
                });
            }
        }

        if self.plan.temporary_folder.is_some() {
            commands.push(Command::Cleanup);
        }

        commands.push(Command::Finish { folder });
        self.write_total = Self::count(
            commands
                .iter()
                .filter(|command| matches!(command, Command::Write { .. }))
                .count(),
        );
        self.batches = Self::pack(commands);
    }

    /// Batches of `commands` whose lines stay within [`DeployLine::PART_LIMIT`], unless one command alone is larger.
    fn pack(commands: Vec<Command>) -> VecDeque<Vec<EncodedCommand>> {
        let mut batches = VecDeque::new();
        let mut batch: Vec<EncodedCommand> = Vec::new();
        let mut size = 0;

        for command in commands {
            let entry = EncodedCommand::new(command);

            if !batch.is_empty()
                && DeployLine::frame_size(batch.len() + 1) + size + entry.size()
                    > DeployLine::PART_LIMIT
            {
                batches.push_back(std::mem::take(&mut batch));
                size = 0;
            }

            size += entry.size();
            batch.push(entry);
        }

        if !batch.is_empty() {
            batches.push_back(batch);
        }

        batches
    }

    fn send_batch(&mut self) -> String {
        let batch = self
            .batches
            .pop_front()
            .expect("a session sends a batch until Finish");

        self.batch = batch
            .iter()
            .map(|command| command.command.clone())
            .collect();
        self.parts = DeployLine::split(&DeployLine::write(&batch)).into();

        self.parts
            .pop_front()
            .expect("a line has at least one part")
    }

    /// Records `failure` and sends the commands that delete the temporary folder and end the script; a failure while
    /// closing ends the script at once.
    fn close(&mut self, failure: DeployError) -> String {
        if self.failure.is_none() {
            self.failure = Some(failure);
        }

        let mut commands = Vec::new();

        if self.stage == Stage::Write && self.plan.temporary_folder.is_some() {
            commands.push(Command::Cleanup);
        }

        commands.push(Command::Finish {
            folder: String::new(),
        });
        self.stage = Stage::Close;
        self.batches = Self::pack(commands);

        self.send_batch()
    }

    fn count(length: usize) -> u32 {
        u32::try_from(length).unwrap_or(u32::MAX)
    }

    fn describe(command: &Command) -> String {
        match command {
            Command::Check { folder, .. } => format!("Checking the assets in {folder}"),
            Command::Write {
                path,
                is_temporary: true,
                ..
            } => format!("Writing the temporary file {path}"),
            Command::Write { path, .. } => format!("Writing {path}"),
            Command::Compile { entry, .. } => format!("Compiling {entry}"),
            Command::Cleanup => "Deleting the temporary folder".to_owned(),
            Command::Finish { .. } => "Writing the asset record".to_owned(),
        }
    }
}

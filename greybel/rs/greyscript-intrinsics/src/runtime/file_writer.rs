use greyhack_behaviour::path;

use super::{GreyHackError, ServerConnection};
use crate::protocol::{
    ClientEnd, ComputerCreateFolder, ComputerFile, ComputerTouch, EndProgram, FileChange,
    FileContent, FileDelete, FileGetContent, FileIsFolder, FileSetContent, ObjectId, Outcome,
    ProgramId, ProgramSession, StartProgram,
};

/// Uses a dedicated program session, as Grey Hack's message hook does for build files.
pub struct WorldFileWriter {
    server: ServerConnection,
    program: ProgramId,
    computer: ObjectId,
}

impl WorldFileWriter {
    pub async fn start(server: &ServerConnection, user: &str) -> Result<Self, GreyHackError> {
        let ProgramSession { program, shell, .. } = server
            .channel()
            .send_start_program(&StartProgram {
                user: user.into(),
                path: None,
                safe_terminal: false,
            })?
            .await?;

        Ok(Self {
            server: server.clone(),
            program,
            computer: shell,
        })
    }

    pub async fn write(&self, file_path: &str, content: &str) -> Result<(), GreyHackError> {
        let mut folder = String::from("/");

        for segment in path::parent(file_path)
            .split('/')
            .filter(|segment| !segment.is_empty())
        {
            let folder_path = path::join(&folder, segment);

            match self.find_file(&folder_path).await? {
                Some(entry) => {
                    if !self.is_folder(entry).await? {
                        return Err(GreyHackError::FileInPlace(folder_path));
                    }
                }
                None => {
                    let outcome = self
                        .server
                        .channel()
                        .send_computer_create_folder(&ComputerCreateFolder {
                            program: self.program,
                            computer: self.computer,
                            folder: folder.clone().into(),
                            name: segment.to_owned().into(),
                        })?
                        .await?;

                    self.check_creation(outcome, &folder_path).await?;
                }
            }

            folder = folder_path;
        }

        let file = match self.find_file(file_path).await? {
            Some(file) => file,
            None => {
                let outcome = self
                    .server
                    .channel()
                    .send_computer_touch(&ComputerTouch {
                        program: self.program,
                        computer: self.computer,
                        folder: folder.into(),
                        name: path::file_name(file_path).to_owned().into(),
                    })?
                    .await?;

                self.check_creation(outcome, file_path).await?;

                self.find_file(file_path)
                    .await?
                    .ok_or_else(|| GreyHackError::FileCreation(file_path.to_owned()))?
            }
        };

        if self.is_folder(file).await? {
            return Err(GreyHackError::FolderInPlace(file_path.to_owned()));
        }

        let outcome = self
            .server
            .channel()
            .send_file_set_content(&FileSetContent {
                program: self.program,
                file,
                content: content.to_owned().into(),
            })?
            .await?;

        Self::check_outcome(outcome)
    }

    /// The text of a file; `None` when it is missing, a folder or unreadable.
    pub async fn read(&self, file_path: &str) -> Result<Option<String>, GreyHackError> {
        let Some(file) = self.find_file(file_path).await? else {
            return Ok(None);
        };

        if self.is_folder(file).await? {
            return Ok(None);
        }

        let content = self
            .server
            .channel()
            .send_file_get_content(&FileGetContent {
                program: self.program,
                file,
            })?
            .await?;

        Ok(match content {
            FileContent::Content(text) => Some(text),
            FileContent::Null | FileContent::Failure(_) => None,
        })
    }

    /// A missing file counts as deleted.
    pub async fn delete(&self, file_path: &str) -> Result<(), GreyHackError> {
        let Some(file) = self.find_file(file_path).await? else {
            return Ok(());
        };
        let change = self
            .server
            .channel()
            .send_file_delete(&FileDelete {
                program: self.program,
                file,
            })?
            .await?;

        match change {
            FileChange::Failure(failure) => Err(GreyHackError::WriteRefusal(failure)),
            FileChange::Null | FileChange::Done => Ok(()),
        }
    }

    pub async fn end(self) {
        if let Ok(end) = self.server.channel().send_end_program(&EndProgram {
            program: self.program,
            reason: ClientEnd::Finished,
        }) {
            let _ = end.await;
        }
    }

    async fn find_file(&self, file_path: &str) -> Result<Option<ObjectId>, GreyHackError> {
        Ok(self
            .server
            .channel()
            .send_computer_file(&ComputerFile {
                program: self.program,
                computer: self.computer,
                path: file_path.to_owned().into(),
            })?
            .await?)
    }

    async fn is_folder(&self, file: ObjectId) -> Result<bool, GreyHackError> {
        Ok(self
            .server
            .channel()
            .send_file_is_folder(&FileIsFolder {
                program: self.program,
                file,
            })?
            .await?
            .unwrap_or(false))
    }

    /// A failure counts as success when the file exists after all: another launch into the same world can create it
    /// at the same time.
    async fn check_creation(&self, outcome: Outcome, file_path: &str) -> Result<(), GreyHackError> {
        match Self::check_outcome(outcome) {
            Err(error) if self.find_file(file_path).await?.is_none() => Err(error),
            _ => Ok(()),
        }
    }

    fn check_outcome(outcome: Outcome) -> Result<(), GreyHackError> {
        match outcome {
            Outcome::Failure(failure) => Err(GreyHackError::WriteRefusal(failure)),
            _ => Ok(()),
        }
    }
}

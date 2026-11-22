use std::path::Path;
use std::process::Stdio as ProcessStdio;

use duplex_driver_stdio::StreamDriver;
use futures_channel::mpsc::{self, UnboundedSender};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

use super::process_group::ProcessGroup;
use crate::protocol::server::Stdio;
use crate::{ProgramEnd, ProgramInstance, TASK_VARIABLE, TextLine, TextStream};

/// A program the daemon starts as a process in a process group of its own, on Windows a job object, so that ending it
/// also ends the processes it started.
pub(super) struct ProgramProcess;

impl ProgramProcess {
    /// Starts `program` with `arguments` in `folder` as task `task`. A [`Stdio::Protocol`] program gets
    /// `GREYBEL_TASK` and its standard input and output become the transport.
    pub(super) fn start(
        program: &Path,
        arguments: &[String],
        folder: Option<&Path>,
        stdio: Stdio,
        task: u64,
    ) -> std::io::Result<ProgramInstance<StreamDriver>> {
        let mut command = Command::new(program);

        command
            .args(arguments)
            .stdin(match stdio {
                Stdio::Protocol => ProcessStdio::piped(),
                Stdio::Text => ProcessStdio::null(),
            })
            .stdout(ProcessStdio::piped())
            .stderr(ProcessStdio::piped())
            .kill_on_drop(true);

        if stdio == Stdio::Protocol {
            command.env(TASK_VARIABLE, task.to_string());
        }

        if let Some(folder) = folder {
            command.current_dir(folder);
        }

        #[cfg(unix)]
        command.process_group(0);
        #[cfg(windows)]
        {
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;

            command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
        }

        let mut child = command.spawn()?;
        let pid = child.id();
        let group = ProcessGroup::of(&child);
        let (lines, text) = mpsc::unbounded();

        if let Some(stderr) = child.stderr.take() {
            tokio::task::spawn_local(Self::read_lines(stderr, TextStream::Log, lines.clone()));
        }

        let transport = match stdio {
            Stdio::Protocol => child
                .stdout
                .take()
                .zip(child.stdin.take())
                .map(|(stdout, stdin)| StreamDriver::create_transport(stdout, stdin)),
            Stdio::Text => {
                if let Some(stdout) = child.stdout.take() {
                    tokio::task::spawn_local(Self::read_lines(stdout, TextStream::Output, lines));
                }

                None
            }
        };
        let (kill, kill_request) = oneshot::channel();

        Ok(ProgramInstance {
            pid,
            transport,
            text,
            end: Box::pin(Self::program_end(child, group, kill_request)),
            kill: Box::new(move || {
                let _ = kill.send(());
            }),
        })
    }

    /// The end of `child`: its exit, or once `kill_request` fires, its exit after it and the processes of its `group`
    /// are killed.
    async fn program_end(
        mut child: Child,
        group: ProcessGroup,
        kill_request: oneshot::Receiver<()>,
    ) -> ProgramEnd {
        let status = tokio::select! {
            status = child.wait() => status,
            Ok(()) = kill_request => {
                group.kill();
                let _ = child.start_kill();

                child.wait().await
            }
        };

        match status {
            Ok(status) => ProgramEnd::Exit {
                code: status.code(),
            },
            Err(error) => ProgramEnd::Failure {
                message: error.to_string(),
            },
        }
    }

    /// Passes each line of `stream` to `lines` as `kind` until it ends.
    async fn read_lines(
        stream: impl AsyncRead + Unpin,
        kind: TextStream,
        lines: UnboundedSender<TextLine>,
    ) {
        let mut reader = BufReader::new(stream).lines();

        while let Ok(Some(text)) = reader.next_line().await {
            if lines
                .unbounded_send(TextLine { stream: kind, text })
                .is_err()
            {
                return;
            }
        }
    }
}

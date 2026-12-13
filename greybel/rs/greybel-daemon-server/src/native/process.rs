use std::path::{Path, PathBuf};
use std::process::Stdio as ProcessStdio;
use std::time::Instant;

use duplex_driver_stream::StreamDriver;
use futures_channel::mpsc::{self, UnboundedSender};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

use super::block::ProgramBlock;
use super::process_group::ProcessGroup;
use crate::protocol::server::Stdio;
use crate::{ProgramEnd, ProgramInstance, TASK_VARIABLE, TextLine, TextStream};

pub(super) struct ProgramProcess;

impl ProgramProcess {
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

        let start = Instant::now();
        let mut child = command.spawn()?;
        let pid = child.id();
        let group = ProcessGroup::from_child(&child);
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
        let (kill_sender, kill_request) = oneshot::channel();

        Ok(ProgramInstance {
            pid,
            transport,
            text,
            end: Box::pin(Self::supervise(
                child,
                group,
                kill_request,
                program.to_owned(),
                start,
            )),
            kill_callback: Box::new(move || {
                let _ = kill_sender.send(());
            }),
        })
    }

    async fn supervise(
        mut child: Child,
        group: ProcessGroup,
        kill_request: oneshot::Receiver<()>,
        program: PathBuf,
        start: Instant,
    ) -> ProgramEnd {
        let mut has_kill_request = false;
        let status = tokio::select! {
            status = child.wait() => status,
            Ok(()) = kill_request => {
                has_kill_request = true;
                group.kill();
                let _ = child.start_kill();

                child.wait().await
            }
        };

        match status {
            Ok(status) if has_kill_request => ProgramEnd::Exit {
                code: status.code(),
            },
            Ok(status) => match ProgramBlock::from_exit(&program, status, start.elapsed()) {
                Some(block) => ProgramEnd::Failure {
                    message: block.to_string(),
                },
                None => ProgramEnd::Exit {
                    code: status.code(),
                },
            },
            Err(error) => ProgramEnd::Failure {
                message: error.to_string(),
            },
        }
    }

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

use std::io;
use std::path::{Path, PathBuf};

use duplex_driver_process::{Command, Exit, Process, StderrMode};
use duplex_driver_stream::StreamDriver;
use futures_channel::mpsc;
use tokio::sync::oneshot;

use super::block::ProgramBlock;
use crate::{ProgramEnd, ProgramInstance, TASK_VARIABLE};

pub(super) struct ProgramProcess;

impl ProgramProcess {
    pub(super) fn start(
        program: &Path,
        arguments: &[String],
        folder: Option<&Path>,
        task: u64,
    ) -> io::Result<ProgramInstance<StreamDriver>> {
        let (lines, log) = mpsc::unbounded();
        let mut command = Command::new(program)
            .args(arguments)
            .env(TASK_VARIABLE, task.to_string())
            .stderr(StderrMode::lines(move |line| {
                let _ = lines.unbounded_send(line.to_owned());
            }))
            .kill_tree(true)
            .hide_window(true);

        if let Some(folder) = folder {
            command = command.current_dir(folder);
        }

        let process = command.spawn()?;
        let (kill_sender, kill_request) = oneshot::channel();

        Ok(ProgramInstance {
            pid: process.id(),
            transport: process.transport().clone(),
            log,
            end: Box::pin(Self::supervise(process, kill_request, program.to_owned())),
            kill_callback: Box::new(move || {
                let _ = kill_sender.send(());
            }),
        })
    }

    async fn supervise(
        process: Process,
        kill_request: oneshot::Receiver<()>,
        program: PathBuf,
    ) -> ProgramEnd {
        let exit = tokio::select! {
            exit = process.wait() => exit,
            Ok(()) = kill_request => process.kill().await,
        };

        match exit {
            Ok(Exit {
                status: Some(status),
                is_kill: false,
                run_time,
            }) => match ProgramBlock::from_exit(&program, status, run_time) {
                Some(block) => ProgramEnd::Failure {
                    message: block.to_string(),
                },
                None => ProgramEnd::Exit {
                    code: status.code(),
                },
            },
            Ok(exit) => ProgramEnd::Exit {
                code: exit.status.and_then(|status| status.code()),
            },
            Err(error) => ProgramEnd::Failure {
                message: error.to_string(),
            },
        }
    }
}

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_interpreter::{
    ContextExit, NativeFuture, NativeOutput, PrintOptions, RuntimeError, RuntimeErrorKind, Stdout,
    Vm,
};
use greybel_source_map::{Location, SourceMap};

use crate::game::client::state::reset_custom_object;
use crate::game::{game, session_mut};
use crate::protocol::{ClientEnd, EndProgram, ProgramChannel, ProgramId};

pub(super) struct ChildEnd {
    pub(super) program: ProgramId,
    pub(super) server: Rc<dyn ProgramChannel>,
    pub(super) stdout: Rc<dyn Stdout>,
    pub(super) source_map: SourceMap,
    pub(super) launcher_folder: Rc<RefCell<Option<String>>>,
    pub(super) terminal_exit: Option<Rc<Cell<bool>>>,
}

impl ChildEnd {
    pub(super) fn finish(self, vm: &mut Vm, exit: ContextExit) -> NativeFuture {
        let reason = match exit {
            ContextExit::Completion
                if self
                    .terminal_exit
                    .as_ref()
                    .is_some_and(|terminal_exit| terminal_exit.get()) =>
            {
                ClientEnd::Exited
            }
            ContextExit::Completion => ClientEnd::Finished,
            ContextExit::Termination => ClientEnd::Acknowledged,
            ContextExit::Failure(_)
                if game(vm).is_ok_and(|game| game.server.has_ended(self.program)) =>
            {
                ClientEnd::Acknowledged
            }
            ContextExit::Failure(error) => {
                self.stdout.print(
                    &format_crash_report(&error, &self.source_map),
                    PrintOptions::default(),
                );

                let _ = reset_custom_object(vm);

                ClientEnd::Error
            }
        };

        if let Ok(game) = game(vm) {
            game.launches.borrow_mut().pop();
            game.server.deregister(self.program);
        }

        if let Some(folder) = self.launcher_folder.borrow_mut().take()
            && let Ok(session) = session_mut(vm)
        {
            session.current_path = folder;
        }

        Box::pin(self.send(reason, true))
    }

    pub(super) async fn send(self, reason: ClientEnd, success: bool) -> NativeOutput {
        let end = self.server.send_end_program(&EndProgram {
            program: self.program,
            reason,
        });

        if let Ok(end) = end {
            let _ = end.await;
        }

        NativeOutput::new(success)
    }
}

fn format_crash_report(error: &RuntimeError, source_map: &SourceMap) -> String {
    if error.kind == RuntimeErrorKind::MemoryLimit {
        return format!("<b>{error}</b>");
    }

    let location = error
        .stack
        .first()
        .map(|at| match source_map.locate(at.line) {
            Some(Location { source: "", line }) => format!(" [line {line}]"),
            Some(Location { source, line }) => format!(" [{source} line {line}]"),
            None => format!(" [{} line {}]", at.path, at.line),
        })
        .unwrap_or_default();

    format!("<color=red>Runtime Error: {error}{location}</color>")
}

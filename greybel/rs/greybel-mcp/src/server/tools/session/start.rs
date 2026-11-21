use greybel_documents_fs_provider::FsProvider;
use greybel_project::Place;
use rmcp::{Peer, RoleServer};

use super::SessionError;
use super::command::SessionKind;
use super::program::ProgramSession;
use super::request::SessionStartRequest;
use super::table::SessionInfo;
use super::user_prompt::UserPrompt;
use crate::server::program::{Program, RuntimeEnvironment};
use crate::server::request::{BreakpointRequest, KeyInput, RequestProject, SourceDocument};

/// One session `session_start` launches: its kind, its program's source, the request's settings and its group.
pub(super) struct SessionStart<'a> {
    pub(super) kind: SessionKind,
    pub(super) source: SourceDocument,
    pub(super) request: &'a SessionStartRequest,
    pub(super) group: Option<String>,
}

impl SessionStart<'_> {
    /// Launches the program on `runtime` in `place`, with the breakpoints of the request set first; returns the
    /// session, what `session_list` shows of it, and notes on rejected breakpoints.
    pub(super) async fn launch(
        self,
        runtime: &RuntimeEnvironment,
        place: Place,
        peer: &Peer<RoleServer>,
    ) -> Result<(ProgramSession, SessionInfo, String), SessionError> {
        let request = self.request;
        let (entry, mut memory) = self.source.documents();

        if self.kind == SessionKind::Repl {
            let code = memory
                .get(&entry)
                .cloned()
                .or_else(|| FsProvider::text(&entry))
                .unwrap_or_default();

            memory.insert(entry.clone(), format!("{code}\ndebugger"));
        }

        let mut project = RequestProject::open(&entry, request.profile.as_deref())?;

        project.set_run(request.seed.clone(), request.params.clone());

        let breakpoints = BreakpointRequest::by_file(request.breakpoints.clone(), &entry)?;
        let program = Program::new(
            &project,
            (entry.clone(), memory),
            place,
            request.variables.clone(),
            request.input.clone(),
            self.kind != SessionKind::Run,
        )
        .with_keys(KeyInput::key_presses(&request.keys)?)
        .with_interactive_input();
        let split_rule = program.split_rule;
        let started_runtime = program
            .start_runtime(runtime)
            .await
            .map_err(|failure| SessionError::Launch { failure })?;
        let notes =
            ProgramSession::apply_breakpoints(started_runtime.runtime(), &breakpoints).await;
        let program_run = started_runtime.launch(&program.launch);
        let info = SessionInfo {
            kind: self.kind,
            group: self.group,
            program: FsProvider::display_path(&entry),
        };
        let session = ProgramSession::new(
            self.kind,
            entry,
            program_run,
            breakpoints.keys().cloned().collect(),
            split_rule,
            request.watch.clone(),
            request.prompt_user.then(|| UserPrompt::new(peer.clone())),
        );

        Ok((session, info, notes))
    }
}

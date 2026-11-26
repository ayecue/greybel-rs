use greybel_documents_fs_provider::FsProvider;
use greybel_project::LaunchTarget;
use rmcp::{Peer, RoleServer};

use super::SessionError;
use super::command::SessionKind;
use super::program::ProgramSession;
use super::request::SessionStartRequest;
use super::table::SessionInfo;
use super::user_prompt::UserPrompt;
use crate::server::program::{Program, RuntimeEnvironment};
use crate::server::request::{BreakpointRequest, KeyInput, RequestProject, SourceDocument};

pub(super) struct SessionStart<'a> {
    pub(super) kind: SessionKind,
    pub(super) source: SourceDocument,
    pub(super) request: &'a SessionStartRequest,
    pub(super) group: Option<String>,
}

impl SessionStart<'_> {
    pub(super) async fn launch(
        self,
        runtime: &RuntimeEnvironment,
        place: LaunchTarget,
        peer: &Peer<RoleServer>,
    ) -> Result<(ProgramSession, SessionInfo, String), SessionError> {
        let request = self.request;
        let (entry, mut memory) = self.source.into_documents();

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

        let breakpoints = BreakpointRequest::group_by_file(request.breakpoints.clone(), &entry)?;
        let program = Program::new(
            &project,
            (entry.clone(), memory),
            place,
            request.variables.clone(),
            request.input.clone(),
            self.kind != SessionKind::Run,
        )
        .with_keys(KeyInput::parse_key_presses(&request.keys)?)
        .with_interactive_input();
        let split_rule = program.split_rule;
        let program_runtime = program
            .start_runtime(runtime)
            .await
            .map_err(|failure| SessionError::Launch { failure })?;
        let notes =
            ProgramSession::apply_breakpoints(program_runtime.runtime(), &breakpoints).await;
        let program_run = program_runtime.launch(&program.launch);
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

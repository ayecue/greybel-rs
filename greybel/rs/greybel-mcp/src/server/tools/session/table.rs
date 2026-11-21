use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rmcp::model::{CallToolResult, ContentBlock};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::Instant;

use super::SessionError;
use super::command::{SessionCommand, SessionKind, SessionPhase, SessionReply};
use super::program::ProgramSession;
use super::request::SessionWait;

type CommandSender = mpsc::UnboundedSender<(SessionCommand, oneshot::Sender<SessionReply>)>;

/// The sessions of a server, by id. Each session's program runs in a task of the server's `LocalSet` that records
/// its stops, input requests and exit as they happen; a session no call reaches for [`Self::IDLE_LIMIT`] ends.
#[derive(Clone, Default)]
pub struct SessionTable {
    state: Arc<Mutex<SessionTableState>>,
    /// Notified when a session's program prints, stops, requests input or ends, and when a session handled a command
    /// other than a status request.
    changes: Arc<Notify>,
}

#[derive(Default)]
struct SessionTableState {
    next_id: u32,
    sessions: BTreeMap<u32, SessionEntry>,
}

/// A session's command channel and what describes it in `session_list`.
struct SessionEntry {
    commands: CommandSender,
    info: SessionInfo,
}

/// Session metadata displayed by `session_list`: kind, group, and program.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub kind: SessionKind,
    pub group: Option<String>,
    /// The program's file as the user names it, such as `src/server.src`.
    pub program: String,
}

impl SessionTable {
    pub const IDLE_LIMIT: Duration = Duration::from_secs(600);
    pub const SESSION_LIMIT: usize = 8;

    /// Whether `count` more sessions may start.
    pub fn has_capacity(&self, count: usize) -> bool {
        self.lock().sessions.len() + count <= Self::SESSION_LIMIT
    }

    /// Registers `session` and runs it until it ends, idles or the table drops it; returns its id.
    pub fn add(&self, mut session: ProgramSession, info: SessionInfo) -> u32 {
        let (commands, mut receiver) = mpsc::unbounded_channel();
        let id = {
            let mut state = self.lock();

            state.next_id += 1;

            let id = state.next_id;

            state.sessions.insert(id, SessionEntry { commands, info });

            id
        };
        let table = self.clone();
        let changes = Arc::clone(&self.changes);

        session.set_id(id);
        session.notify_changes_to(Arc::clone(&changes));
        tokio::task::spawn_local(async move {
            let mut last_command = Instant::now();

            loop {
                tokio::select! {
                    received = receiver.recv() => {
                        let Some((command, reply)) = received else {
                            session.terminate().await;

                            break;
                        };

                        last_command = Instant::now();

                        let is_status = matches!(command, SessionCommand::Status { .. });
                        let response = session.handle(command).await;
                        let is_over = response.is_session_over;

                        let _ = reply.send(response);

                        if !is_status {
                            changes.notify_waiters();
                        }

                        if is_over {
                            break;
                        }
                    }
                    event = session.next_event(), if !session.is_over() => {
                        session.record_event(event).await;
                        changes.notify_waiters();
                    }
                    () = tokio::time::sleep_until(last_command + Self::IDLE_LIMIT) => {
                        session.terminate().await;

                        break;
                    }
                }
            }

            table.lock().sessions.remove(&id);
            changes.notify_waiters();
        });

        id
    }

    pub async fn send(&self, id: u32, command: SessionCommand) -> Result<SessionReply, String> {
        let (reply, response) = oneshot::channel();

        self.lock()
            .sessions
            .get(&id)
            .ok_or_else(|| format!("There is no session {id}; start one with session_start."))?
            .commands
            .send((command, reply))
            .map_err(|_| Self::end_message(id))?;

        response.await.map_err(|_| Self::end_message(id))
    }

    pub fn member_ids(&self, group: &str) -> Vec<u32> {
        self.lock()
            .sessions
            .iter()
            .filter(|(_, entry)| entry.info.group.as_deref() == Some(group))
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn list(&self) -> Vec<(u32, SessionInfo)> {
        self.lock()
            .sessions
            .iter()
            .map(|(id, entry)| (*id, entry.info.clone()))
            .collect()
    }

    /// Waits until one of `ids` stops, requests input or ends, or with `until_output` until one of them printed that
    /// text since its previous report or ended, or until `wait` passes.
    pub async fn wait_for_sessions(&self, ids: &[u32], until_output: Option<&str>, wait: Duration) {
        self.wait_for_sessions_on(ids, until_output, false, wait)
            .await;
    }

    /// Waits until every one of `ids` stops, requests input or ends, or until `wait` passes.
    pub async fn wait_for_every_session(&self, ids: &[u32], wait: Duration) {
        self.wait_for_sessions_on(ids, None, true, wait).await;
    }

    async fn wait_for_sessions_on(
        &self,
        ids: &[u32],
        until_output: Option<&str>,
        is_every_session: bool,
        wait: Duration,
    ) {
        let deadline = Instant::now() + wait;

        loop {
            let change = self.changes.notified();
            let mut change = std::pin::pin!(change);

            change.as_mut().enable();

            let mut phases = Vec::with_capacity(ids.len());
            let mut has_output_match = false;

            for &id in ids {
                let command = SessionCommand::Status {
                    until_output: until_output.map(str::to_owned),
                };

                match self.send(id, command).await {
                    Ok(status) => {
                        phases.push(status.phase);
                        has_output_match |= status.has_output_match;
                    }
                    Err(_) => phases.push(SessionPhase::Exit),
                }
            }

            let is_complete = match until_output {
                Some(_) => {
                    has_output_match
                        || phases.contains(&SessionPhase::Exit)
                        || phases.iter().all(|phase| *phase != SessionPhase::Execution)
                }
                None if is_every_session => {
                    phases.iter().all(|phase| *phase != SessionPhase::Execution)
                }
                None => phases.iter().any(|phase| *phase != SessionPhase::Execution),
            };

            if is_complete {
                return;
            }

            tokio::select! {
                () = change => {}
                () = tokio::time::sleep_until(deadline) => return,
            }
        }
    }

    /// Sends the command `command` makes to each of `ids`, then lets them run for `wait_seconds` and reports them; a
    /// refused command is returned instead.
    pub(super) async fn send_and_report(
        &self,
        ids: &[u32],
        command: impl Fn() -> SessionCommand,
        wait_seconds: Option<f64>,
    ) -> Result<CallToolResult, SessionError> {
        for &id in ids {
            let reply = self
                .send(id, command())
                .await
                .map_err(SessionError::Session)?;

            if reply.is_error {
                return Ok(reply.into_result());
            }
        }

        self.wait_for_sessions(ids, None, SessionWait::of(wait_seconds))
            .await;

        Ok(self.report(ids).await)
    }

    /// The state and new output of each of `ids`.
    pub(super) async fn report(&self, ids: &[u32]) -> CallToolResult {
        let mut replies = Vec::with_capacity(ids.len());

        for &id in ids {
            match self.send(id, SessionCommand::Report).await {
                Ok(reply) => replies.push(reply),
                Err(message) => return CallToolResult::error(vec![ContentBlock::text(message)]),
            }
        }

        SessionReply::combine(replies)
    }

    /// The reply of session `id` to `command`, as a tool result.
    pub(super) async fn send_to_result(
        &self,
        id: u32,
        command: SessionCommand,
    ) -> Result<CallToolResult, SessionError> {
        self.send(id, command)
            .await
            .map(SessionReply::into_result)
            .map_err(SessionError::Session)
    }

    /// Ends each of `ids`, such as the sessions of a group that didn't start completely.
    pub(super) async fn end(&self, ids: &[u32]) {
        for &id in ids {
            let _ = self.send(id, SessionCommand::End).await;
        }
    }

    fn end_message(id: u32) -> String {
        format!("Session {id} has ended.")
    }

    fn lock(&self) -> MutexGuard<'_, SessionTableState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

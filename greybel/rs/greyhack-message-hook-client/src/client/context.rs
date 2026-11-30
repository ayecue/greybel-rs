use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use greybel_source_map::{LineMap, SourceMap};
use typedef_core::Bytes;

use super::{Client, ClientError, Subscription};
use crate::protocol::greyhack::{
    CaptureTerminalRpc, ContextDebugModeRpc, ContextEvaluateRpc, ContextInjectCodeRpc,
    ContextPassBreakpointRpc, ContextRuntimeStateServerRpc, ContextSetBreakpointsRpc,
    ContextStepRpc, CreateContextRpc, DisposeContextRpc, InputUserServerRpc,
    TerminalFrameConfigRpc, TerminalImageRpc,
};
use crate::protocol::{Breakpoint, DebugValue, GreybelNotification, Payload, StackItem, StepMode};

/// Placeholder terminal PID before `CreatedContext`; actual game PIDs are positive.
const UNKNOWN_PID: i32 = i32::MIN;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextOptions {
    pub source: String,
    pub source_map: SourceMap,
    /// In strict GreyScript compiled by Grey Hack, `debugger` is an identifier, not a breakpoint.
    pub strict_mode: bool,
    pub params: Vec<String>,
    pub filepath: String,
    pub basepath: String,
    pub program_name: String,
    pub debug_mode: bool,
    pub breakpoints: Vec<Breakpoint>,
    pub is_profile_enabled: bool,
    /// With `is_profile_enabled`, also times each source line.
    pub is_line_profile_enabled: bool,
    /// Terminal images to draw from the program's first output, so a program that ends at once still has one.
    pub capture: Option<CaptureOptions>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureOptions {
    pub width: u32,
    pub height: u32,
    pub is_frame_enabled: bool,
}

impl ContextOptions {
    #[must_use]
    pub fn new(
        source: impl Into<String>,
        filepath: impl Into<String>,
        basepath: impl Into<String>,
    ) -> Self {
        Self {
            source: source.into(),
            source_map: SourceMap::default(),
            strict_mode: false,
            params: Vec::new(),
            filepath: filepath.into(),
            basepath: basepath.into(),
            program_name: "myprogram".to_owned(),
            debug_mode: true,
            breakpoints: Vec::new(),
            is_profile_enabled: false,
            is_line_profile_enabled: false,
            capture: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evaluation {
    Value(DebugValue),
    Statements,
    Failure(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuntimeState {
    pub variables: BTreeMap<String, String>,
    pub stacktrace: Vec<StackItem>,
}

#[derive(Clone)]
pub struct Context {
    client: Client,
    id: String,
    terminal_pid: i32,
    initial_events: Arc<Mutex<Option<Subscription>>>,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Context")
            .field("context_id", &self.id)
            .field("terminal_pid", &self.terminal_pid)
            .finish_non_exhaustive()
    }
}

impl Context {
    pub(super) async fn create(
        client: Client,
        options: ContextOptions,
    ) -> Result<Self, ClientError> {
        let context_id = client.generate_id();
        let request = CreateContextRpc {
            context_id: context_id.clone().into(),
            filepath: options.filepath.into(),
            basepath: options.basepath.into(),
            program_name: options.program_name.into(),
            source: Bytes::from_text(&options.source),
            params: Bytes::from_json(&options.params),
            source_map: Bytes::from_json(&LineMap::from_source_map(&options.source_map)),
            strict_mode: options.strict_mode,
            debug_mode: options.debug_mode,
            breakpoints: Bytes::from_json(&options.breakpoints),
            profile: options.is_profile_enabled,
            profile_lines: options.is_profile_enabled && options.is_line_profile_enabled,
            capture_width: options.capture.map_or(0, |capture| {
                i32::try_from(capture.width).unwrap_or(i32::MAX)
            }),
            capture_height: options.capture.map_or(0, |capture| {
                i32::try_from(capture.height).unwrap_or(i32::MAX)
            }),
            capture_frames: options
                .capture
                .is_some_and(|capture| capture.is_frame_enabled),
        };

        let initial_events = {
            let id = context_id.clone();
            let pid = AtomicI32::new(UNKNOWN_PID);

            client.subscribe(move |n| {
                if let GreybelNotification::CreatedContextRpc(creation) = n
                    && creation.context_id == id
                {
                    pid.store(creation.terminal_pid, Ordering::Relaxed);

                    return false;
                }

                let pid = pid.load(Ordering::Relaxed);

                n.context_id() == Some(id.as_str()) || (pid != UNKNOWN_PID && n.matches_pid(pid))
            })
        };
        let target_id = context_id.clone();
        let notification = client
            .request(
                &request,
                move |n| matches!(n, GreybelNotification::CreatedContextRpc(m) if m.context_id == target_id),
                None,
            )
            .await?;
        let GreybelNotification::CreatedContextRpc(reply) = notification else {
            return Err(ClientError::UnexpectedResponse(notification.name()));
        };

        Ok(Self {
            client,
            id: reply.context_id.into_owned(),
            terminal_pid: reply.terminal_pid,
            initial_events: Arc::new(Mutex::new(Some(initial_events))),
        })
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn terminal_pid(&self) -> i32 {
        self.terminal_pid
    }

    #[must_use]
    pub fn events(&self) -> Subscription {
        let initial = self
            .initial_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();

        if let Some(initial) = initial {
            return initial;
        }

        let (id, pid) = (self.id.clone(), self.terminal_pid);

        self.client
            .subscribe(move |n| n.belongs_to_context(&id, pid))
    }

    pub async fn set_debug_mode(&self, active: bool) -> Result<(), ClientError> {
        let request = ContextDebugModeRpc {
            context_id: self.id.clone().into(),
            active_breakpoint: active,
        };

        self.client.send(&request).await
    }

    pub async fn inject_code(&self, source: &str) -> Result<(), ClientError> {
        let request = ContextInjectCodeRpc {
            context_id: self.id.clone().into(),
            source: Bytes::from_text(source),
        };

        self.client.send(&request).await
    }

    pub async fn step(&self, mode: StepMode) -> Result<(), ClientError> {
        self.client
            .send(&ContextStepRpc {
                context_id: self.id.clone().into(),
                mode: mode as i32,
            })
            .await
    }

    pub async fn pass_breakpoint(&self) -> Result<(), ClientError> {
        self.client
            .send(&ContextPassBreakpointRpc {
                context_id: self.id.clone().into(),
            })
            .await
    }

    pub async fn set_breakpoints(&self, breakpoints: &[Breakpoint]) -> Result<(), ClientError> {
        self.client
            .send(&ContextSetBreakpointsRpc {
                context_id: self.id.clone().into(),
                breakpoints: Bytes::from_json(breakpoints),
            })
            .await
    }

    pub async fn evaluate(&self, code: &str) -> Result<Evaluation, ClientError> {
        let id = self.id.clone();
        let notification = self
            .client
            .request(
                &ContextEvaluateRpc {
                    context_id: id.clone().into(),
                    code: Bytes::from_text(code),
                },
                move |n| matches!(n, GreybelNotification::ContextEvaluatedRpc(m) if m.context_id == id),
                None,
            )
            .await?;
        let GreybelNotification::ContextEvaluatedRpc(reply) = notification else {
            return Err(ClientError::UnexpectedResponse(notification.name()));
        };

        Ok(if reply.failed {
            Evaluation::Failure(reply.message.into_owned())
        } else if reply.has_value {
            Evaluation::Value(reply.value.decode_json().unwrap_or_default())
        } else {
            Evaluation::Statements
        })
    }

    pub async fn send_input(&self, content: &str) -> Result<(), ClientError> {
        let request = InputUserServerRpc {
            zip_linea: Bytes::from_text(content),
            terminal_pid: self.terminal_pid,
        };

        self.client.send(&request).await
    }

    pub async fn request_runtime_state(&self) -> Result<RuntimeState, ClientError> {
        let id = self.id.clone();
        let request = ContextRuntimeStateServerRpc {
            context_id: id.clone().into(),
        };
        let notification = self
            .client
            .request(
                &request,
                move |n| matches!(n, GreybelNotification::ContextRuntimeStateClientRpc(m) if m.context_id == id),
                None,
            )
            .await?;

        match notification {
            GreybelNotification::ContextRuntimeStateClientRpc(m) => Ok(RuntimeState {
                variables: m.states.decode_json().unwrap_or_default(),
                stacktrace: m.stacktrace.decode_json().unwrap_or_default(),
            }),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn request_variables(&self) -> Result<BTreeMap<String, String>, ClientError> {
        self.request_runtime_state()
            .await
            .map(|state| state.variables)
    }

    pub async fn capture_terminal(
        &self,
        width: u32,
        height: u32,
    ) -> Result<TerminalImageRpc<'static>, ClientError> {
        let id = self.id.clone();
        let notification = self
            .client
            .request(
                &CaptureTerminalRpc {
                    context_id: id.clone().into(),
                    width: i32::try_from(width).unwrap_or(i32::MAX),
                    height: i32::try_from(height).unwrap_or(i32::MAX),
                },
                move |n| matches!(n, GreybelNotification::TerminalImageRpc(m) if m.context_id == id),
                None,
            )
            .await?;

        match notification {
            GreybelNotification::TerminalImageRpc(image) => Ok(image),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn configure_frames(
        &self,
        width: u32,
        height: u32,
        is_enabled: bool,
    ) -> Result<TerminalImageRpc<'static>, ClientError> {
        let id = self.id.clone();
        let notification = self
            .client
            .request(
                &TerminalFrameConfigRpc {
                    context_id: id.clone().into(),
                    width: i32::try_from(width).unwrap_or(i32::MAX),
                    height: i32::try_from(height).unwrap_or(i32::MAX),
                    enabled: is_enabled,
                },
                move |n| matches!(n, GreybelNotification::TerminalImageRpc(m) if m.context_id == id),
                None,
            )
            .await?;

        match notification {
            GreybelNotification::TerminalImageRpc(image) => Ok(image),
            other => Err(ClientError::UnexpectedResponse(other.name())),
        }
    }

    pub async fn dispose(&self) -> Result<(), ClientError> {
        self.client
            .send(&DisposeContextRpc {
                context_id: self.id.clone().into(),
            })
            .await
    }
}

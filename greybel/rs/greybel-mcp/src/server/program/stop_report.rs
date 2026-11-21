use std::fmt::Write as _;

use greybel_runtime::protocol::{Breakpoint, StopNotice, StopReason};
use greybel_runtime_client::RuntimeClient;

use crate::server::request::Location;

/// Debugger stop locations, call stacks, variables, and watch values.
pub struct StopReport {
    watch: Vec<String>,
    max_stops: u32,
    stops: u32,
    stops_after_limit: u32,
    text: String,
}

impl StopReport {
    /// Most characters of a value shown.
    const VALUE_LIMIT: usize = 200;
    /// Most variables listed per scope.
    const VARIABLE_LIMIT: usize = 40;

    pub fn new(watch: Vec<String>, max_stops: u32) -> Self {
        Self {
            watch,
            max_stops,
            stops: 0,
            stops_after_limit: 0,
            text: String::new(),
        }
    }

    /// Notes the breakpoints of `file` the runtime rejected, such as for an invalid hit condition.
    pub fn add_breakpoint_rejections(&mut self, file: &str, breakpoints: &[Breakpoint]) {
        for breakpoint in breakpoints.iter().filter(|breakpoint| !breakpoint.verified) {
            let reason = breakpoint
                .message
                .as_deref()
                .unwrap_or("the runtime rejected it");

            let _ = writeln!(
                self.text,
                "Breakpoint {file}:{} can't stop: {reason}.",
                breakpoint.line
            );
        }
    }

    /// Whether the report has reached `max_stops`.
    pub const fn is_full(&self) -> bool {
        self.stops >= self.max_stops
    }

    /// Adds the stop of `notice`: its location, call stack, the innermost frame's variables and the watch values.
    pub async fn add_stop(&mut self, controller: &RuntimeClient, notice: &StopNotice) {
        if notice.reason == StopReason::Entry {
            return;
        }

        if self.is_full() {
            self.stops_after_limit += 1;

            return;
        }

        self.stops += 1;

        let description = Self::describe(controller, notice, &self.watch).await;
        let _ = write!(self.text, "\nStop {} {description}", self.stops);
    }

    /// The stop of `notice`: `at <location> (<reason>).`, the call stack, the innermost frame's variables and the
    /// values of `watch`.
    pub async fn describe(
        controller: &RuntimeClient,
        notice: &StopNotice,
        watch: &[String],
    ) -> String {
        let mut text = String::new();
        let place = notice.location.as_ref().map_or_else(
            || "an unknown location".to_owned(),
            |location| {
                Location {
                    uri: &location.uri,
                    line: location.line,
                    character: location.character,
                }
                .to_string()
            },
        );
        let _ = write!(text, "at {place} ({}).", Self::reason(notice.reason));

        let Ok(frames) = controller.stack_trace().await else {
            return text;
        };

        if frames.len() > 1 {
            let calls: Vec<String> = frames
                .iter()
                .map(|frame| {
                    frame.location.as_ref().map_or_else(
                        || frame.name.clone(),
                        |location| {
                            format!(
                                "{} ({})",
                                frame.name,
                                Location {
                                    uri: &location.uri,
                                    line: location.line,
                                    character: location.character,
                                }
                            )
                        },
                    )
                })
                .collect();

            let _ = write!(text, "\n  Calls: {}", calls.join(" <- "));
        }

        if let Some(frame) = frames.first()
            && let Ok(scopes) = controller.scopes(frame.id).await
            && let Some(scope) = scopes.first()
            && let Ok(variables) = controller.variables(scope.reference).await
        {
            let _ = write!(text, "\n  {}:", scope.name);

            for variable in variables.iter().take(Self::VARIABLE_LIMIT) {
                let _ = write!(
                    text,
                    "\n    {} = {} ({})",
                    variable.name,
                    Self::shorten(&variable.value),
                    variable.type_name
                );
            }

            if variables.len() > Self::VARIABLE_LIMIT {
                let _ = write!(
                    text,
                    "\n    ... and {} more",
                    variables.len() - Self::VARIABLE_LIMIT
                );
            }
        }

        for expression in watch {
            let value = match controller.evaluate(expression.clone()).await {
                Ok(Some(evaluation)) => Self::shorten(&evaluation.value),
                Ok(None) => "(a statement)".to_owned(),
                Err(failure) => format!("error: {failure}"),
            };

            let _ = write!(text, "\n  watch {expression} = {value}");
        }

        text
    }

    /// The report: unverified breakpoints, the stops, and how many stops came after the last one shown.
    pub fn text(&self) -> String {
        let mut text = if self.stops == 0 {
            format!("{}The program didn't stop.", self.text)
        } else {
            self.text.trim_start().to_owned()
        };

        if self.is_full() {
            let _ = write!(
                text,
                "\n\nThe breakpoints were removed after stop {}.",
                self.max_stops
            );
        }

        if self.stops_after_limit > 0 {
            let _ = write!(
                text,
                " {} later `debugger` stops weren't shown.",
                self.stops_after_limit
            );
        }

        text
    }

    fn shorten(value: &str) -> String {
        if value.chars().count() > Self::VALUE_LIMIT {
            format!(
                "{}...",
                value.chars().take(Self::VALUE_LIMIT).collect::<String>()
            )
        } else {
            value.to_owned()
        }
    }

    pub const fn reason(reason: StopReason) -> &'static str {
        match reason {
            StopReason::Entry => "entry",
            StopReason::Breakpoint => "breakpoint",
            StopReason::Debugger => "debugger statement",
            StopReason::Step => "step",
            StopReason::Pause => "pause",
        }
    }
}

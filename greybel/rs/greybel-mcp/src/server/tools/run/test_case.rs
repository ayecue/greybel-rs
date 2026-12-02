use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::Exit;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::program::Outcome;
use crate::server::request::{KeyClock, KeyInput, OptionalText, TerminalDetail};

/// One run of `run_tests` and what its terminal and exit must be.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    /// Name shown in the results; defaults to its number.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub name: Option<String>,
    /// The GreyScript file this case runs instead of the request's program, so one cases file can test several
    /// programs; the `greybel.json` in its folder or above applies.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input`. As in Grey Hack, `poll_input` returns
    /// the last key pressed since the previous keyboard-reading poll, else the key still down; calls within 250 ms of that poll return an empty string without restarting the interval.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// What the `keys` times count from, as for `run`: `start` (default), `first_output` or `{"output": "text"}`.
    #[serde(default)]
    pub keys_from: KeyClock,
    /// Execution timeout for this case in seconds, overriding the global `timeout_seconds`: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// The complete terminal text at exit. Trailing spaces of each line and empty lines at the end are ignored.
    pub expected_output: Option<String>,
    /// Texts the terminal must contain at exit.
    #[serde(default)]
    pub contains: Vec<String>,
    /// Texts the terminal must not contain at exit.
    #[serde(default)]
    pub excludes: Vec<String>,
    /// How the program must end: `completion` (default), `crash`, or `any`.
    #[serde(default)]
    pub expected_exit: ExitExpectation,
    /// This case's terminal text in the results, overriding the request's `terminal`: `full`, `text` or `none`.
    pub terminal: Option<TerminalDetail>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExitExpectation {
    #[default]
    Completion,
    Crash,
    Any,
}

pub struct CaseResult {
    label: String,
    problems: Vec<String>,
    screen: String,
    terminal: Option<TerminalDetail>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    cases: Vec<TestCase>,
}

impl TestCase {
    const SCREEN_LIMIT: usize = 4000;
    const SCREEN_LINE_LIMIT: usize = 20;

    pub fn read_file(path: &str) -> Result<Vec<Self>, String> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;

        if value.is_array() {
            serde_json::from_value(value)
        } else {
            serde_json::from_value::<CaseFile>(value).map(|file| file.cases)
        }
        .map_err(|error| error.to_string())
    }

    pub fn check(&self, index: usize, outcome: &Outcome, timeout: Duration) -> CaseResult {
        let label = match &self.name {
            Some(name) => format!("{} \"{name}\"", index + 1),
            None => (index + 1).to_string(),
        };
        let mut problems = Vec::new();
        let is_exit_expected = matches!(
            (self.expected_exit, &outcome.exit),
            (ExitExpectation::Any, Ok(_))
                | (ExitExpectation::Completion, Ok(Exit::Completion))
                | (ExitExpectation::Crash, Ok(Exit::Crash { .. }))
        );

        if !is_exit_expected {
            problems.push(match outcome.format_summary(timeout) {
                Ok(summary) => summary,
                Err(failure) => format!("The program didn't start: {failure}"),
            });
        }

        if let Some(reference) = &self.expected_output {
            problems.extend(Self::find_difference(reference, &outcome.screen));
        }

        for text in &self.contains {
            if !outcome.screen.contains(text.as_str()) {
                problems.push(format!("The terminal doesn't contain {text:?}."));
            }
        }

        for text in &self.excludes {
            if outcome.screen.contains(text.as_str()) {
                problems.push(format!("The terminal contains {text:?}."));
            }
        }

        CaseResult {
            label,
            problems,
            screen: outcome.screen.clone(),
            terminal: self.terminal,
        }
    }

    pub fn format_summary(
        results: &[CaseResult],
        terminal: TerminalDetail,
        terminal_on_pass: bool,
    ) -> String {
        let pass_count = results
            .iter()
            .filter(|result| result.problems.is_empty())
            .count();
        let mut text = format!("{pass_count} of {} cases passed.\n", results.len());

        for result in results {
            let is_pass = result.problems.is_empty();

            let _ = write!(
                text,
                "\n{} {}",
                if is_pass { "PASS" } else { "FAIL" },
                result.label
            );

            for problem in &result.problems {
                let _ = write!(text, "\n  {}", problem.replace('\n', "\n  "));
            }

            if !is_pass || terminal_on_pass {
                text.push_str(&Self::format_screen(
                    &result.screen,
                    result.terminal.unwrap_or(terminal),
                ));
            }
        }

        text
    }

    fn format_screen(screen: &str, terminal: TerminalDetail) -> String {
        let Some(screen) = terminal.select_text(screen.trim_end()) else {
            return String::new();
        };
        let lines: Vec<&str> = screen.lines().collect();
        let omitted_lines = lines.len().saturating_sub(Self::SCREEN_LINE_LIMIT);
        let tail = lines[omitted_lines..].join("\n");
        let omitted_characters = tail.chars().count().saturating_sub(Self::SCREEN_LIMIT);
        let screen: String = tail.chars().skip(omitted_characters).collect();
        let mut text = "\n  Terminal:".to_owned();

        if omitted_lines > 0 {
            let _ = write!(text, "\n  ... {omitted_lines} earlier lines omitted");
        }

        if omitted_characters > 0 {
            let _ = write!(
                text,
                "\n  ... {omitted_characters} earlier characters omitted"
            );
        }

        let _ = write!(text, "\n  {}", screen.replace('\n', "\n  "));

        text
    }

    fn find_difference(reference: &str, actual: &str) -> Option<String> {
        let normalize_lines = |text: &str| -> Vec<String> {
            let mut lines: Vec<String> = text
                .lines()
                .map(|line| line.trim_end().to_owned())
                .collect();

            while lines.last().is_some_and(String::is_empty) {
                lines.pop();
            }

            lines
        };
        let (reference, actual) = (normalize_lines(reference), normalize_lines(actual));
        let line = (0..reference.len().max(actual.len()))
            .find(|&index| reference.get(index) != actual.get(index))?;
        let show =
            |line: Option<&String>| line.map_or("no line".to_owned(), |line| format!("{line:?}"));

        Some(format!(
            "The output differs at line {}: expected {}, got {}.",
            line + 1,
            show(reference.get(line)),
            show(actual.get(line))
        ))
    }
}

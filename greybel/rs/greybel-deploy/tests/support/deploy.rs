use std::path::Path;

use greybel_bundler::{AssetBundle, AssetFile};
use greybel_deploy::{Command, DeployLine, DeploySession, Response};
use greybel_documents::Uri;
use serde_json::Value;
use typecast_core::{Codec, Decode};
use typecast_json::Json;

pub fn create_bundle(files: &[(&str, &str)]) -> AssetBundle {
    AssetBundle {
        ingame_folder: "/root/assets".to_owned(),
        files: files
            .iter()
            .map(|(path, content)| AssetFile {
                source: Uri::parse(&format!("file:///project/{path}")).expect("a file URI"),
                path: (*path).to_owned(),
                content: (*content).to_owned(),
            })
            .collect(),
    }
}

/// Responds to a session's command lines as the deploy script would, without a game.
#[derive(Default)]
pub struct ScriptDouble {
    /// The indexes of the assets that differ, for every `Check`.
    pub differences: Vec<u32>,
    pub deletions: Vec<String>,
    /// The command kind that fails, such as `"compile"`.
    pub failure_kind: Option<&'static str>,
    /// Every batch the session sent, in order.
    pub batches: Vec<Vec<Command>>,
    /// The inputs the session sent, each a line or a part of one.
    pub inputs: Vec<String>,
}

impl ScriptDouble {
    pub fn run(&mut self, session: &mut DeploySession) {
        let mut prompt = DeployLine::encode::<Response>(&[]);
        let mut line = String::new();

        while !session.has_ended() {
            let input = session.respond(&prompt).expect("the session responds");

            self.inputs.push(input.clone());

            if session.has_ended() {
                break;
            }

            if let Some(part) = input.strip_prefix(DeployLine::PART) {
                line.push_str(part);
                prompt = DeployLine::encode::<Response>(&[]);

                continue;
            }

            match input.strip_prefix(DeployLine::LAST_PART) {
                Some(part) => line.push_str(part),
                None => line.push_str(&input),
            }

            let commands = DeployLine::read::<Command>(&std::mem::take(&mut line))
                .expect("the session's line decodes");
            let responses = self.respond(&commands);

            self.batches.push(commands);
            prompt = format!("<size=0>{}</size>", DeployLine::encode(&responses));
        }
    }

    fn respond(&self, commands: &[Command]) -> Vec<Response> {
        let mut has_failure = false;

        commands
            .iter()
            .map(|command| {
                let kind = match command {
                    Command::Check { .. } => "check",
                    Command::Write { .. } => "write",
                    Command::Compile { .. } => "compile",
                    Command::Cleanup => "cleanup",
                    Command::Finish { .. } => "finish",
                    Command::Plan { .. } => "plan",
                };

                if has_failure {
                    return Response::Skipped;
                }

                if self.failure_kind == Some(kind) {
                    has_failure = true;

                    return Response::Failed {
                        message: "refused".to_owned(),
                    };
                }

                match command {
                    Command::Check { .. } => Response::Checked {
                        changed: self.differences.clone(),
                        deleted: self.deletions.clone(),
                    },
                    Command::Write { .. } => Response::Written,
                    Command::Compile {
                        entry, destination, ..
                    } => Response::Compiled {
                        path: format!(
                            "{destination}/{}",
                            entry
                                .rsplit('/')
                                .next()
                                .unwrap_or_default()
                                .trim_end_matches(".src")
                        ),
                    },
                    Command::Cleanup => Response::Cleaned,
                    Command::Finish { .. } => Response::Finished,
                    Command::Plan { .. } => Response::Planned,
                }
            })
            .collect()
    }
}

/// `tests/fixtures/deploy.json`: command, response and progress lines that the Rust codec, the generated GreyScript codec
/// and the deploy script must agree on.
pub struct DeployFixture {
    value: Value,
    is_stale: bool,
}

impl DeployFixture {
    const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/deploy.json");

    pub fn read() -> Self {
        Self {
            value: serde_json::from_str(&std::fs::read_to_string(Self::PATH).expect("the fixture"))
                .expect("valid JSON"),
            is_stale: false,
        }
    }

    pub fn decode_json<T: Decode<Json>>(value: &Value) -> T {
        Json::from_bytes(value.to_string().as_bytes()).expect("a value of the schema")
    }

    pub fn cases(&self, section: &str) -> &[Value] {
        self.value[section].as_array().expect("a section")
    }

    pub fn set_line(&mut self, section: &str, index: usize, line: &str) {
        let case = &mut self.value[section][index]["line"];

        if case.as_str() != Some(line) {
            *case = Value::from(line);
            self.is_stale = true;
        }
    }

    pub fn verify(self) {
        if !self.is_stale {
            return;
        }

        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&self.value).expect("JSON");

            std::fs::write(Path::new(Self::PATH), text + "\n").expect("the fixture");

            return;
        }

        panic!("tests/fixtures/deploy.json has stale lines; run with UPDATE_FIXTURES=1");
    }
}

/// Each batch's commands as short text, such as `write /a.src (temporary)`.
pub fn describe(batches: &[Vec<Command>]) -> Vec<Vec<String>> {
    batches
        .iter()
        .map(|batch| {
            batch
                .iter()
                .map(|command| match command {
                    Command::Check { folder, files } => {
                        format!("check {folder} {}", files.len())
                    }
                    Command::Write {
                        path, is_temporary, ..
                    } => format!(
                        "write {path}{}",
                        if *is_temporary { " (temporary)" } else { "" }
                    ),
                    Command::Compile {
                        entry,
                        destination,
                        allow_import,
                    } => format!("compile {entry} {destination} {allow_import}"),
                    Command::Cleanup => "cleanup".to_owned(),
                    Command::Finish { folder } => format!("finish {folder}"),
                    Command::Plan { writes } => format!("plan {writes}"),
                })
                .collect()
        })
        .collect()
}

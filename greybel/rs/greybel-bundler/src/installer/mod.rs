mod content;

use content::InstallerContent;

use crate::error::{BuildError, Result};
use crate::game_text::{GameText, GameTextList};
use crate::output::BuildOutput;
use crate::scripts::{AUTO_COMPILE, HEADER};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerScript {
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Installer<'a> {
    output: &'a BuildOutput,
    max_chars: usize,
}

impl<'a> Installer<'a> {
    pub const DEFAULT_MAX_CHARS: usize = BuildOutput::GAME_FILE_LIMIT;
    const SELF_DELETE: &str = "d";

    #[must_use]
    pub const fn new(output: &'a BuildOutput, max_chars: usize) -> Self {
        Self { output, max_chars }
    }

    pub fn scripts(&self) -> Result<Vec<InstallerScript>> {
        let header = self.header();
        let mut chunks: Vec<String> = Vec::new();
        let mut current = header.clone();

        for file in &self.output.files {
            let path = GameText(&self.output.ingame_path(file)).to_string();
            let content = InstallerContent::new(&file.code);
            let mut position = 0;
            let mut new = true;

            loop {
                let prefix = format!("m({path},\"");
                let suffix = format!("\",{});", u8::from(new));
                let overhead = GameText(&prefix).len()
                    + GameText(&suffix).len()
                    + GameText(Self::SELF_DELETE).len();
                let available_chars = self.max_chars.saturating_sub(GameText(&current).len());
                let end = if available_chars > overhead {
                    content.cut(position, available_chars - overhead)
                } else {
                    position
                };

                if end == position && position < content.len() || available_chars <= overhead {
                    if current == header {
                        return Err(BuildError::MaxCharsTooSmall {
                            max_chars: self.max_chars,
                            required_chars: GameText(&header).len() + overhead + 1,
                        });
                    }

                    chunks.push(std::mem::take(&mut current) + Self::SELF_DELETE);
                    current.clone_from(&header);
                    continue;
                }

                current.push_str(&prefix);
                current.push_str(content.slice(position..end));
                current.push_str(&suffix);
                position = end;
                new = false;
                if position == content.len() {
                    break;
                }

                chunks.push(std::mem::take(&mut current) + Self::SELF_DELETE);
                current.clone_from(&header);
            }
        }

        let footer = self.footer();

        if GameText(&current).len() + GameText(&footer).len() > self.max_chars {
            chunks.push(std::mem::take(&mut current) + Self::SELF_DELETE);
            current = header + &footer;
        } else {
            current.push_str(&footer);
        }

        chunks.push(current);

        Ok(chunks
            .into_iter()
            .enumerate()
            .map(|(index, code)| InstallerScript {
                name: format!("installer{index}.src"),
                code,
            })
            .collect())
    }

    fn header(&self) -> String {
        let destination = &self.output.destination;
        let auto_compile = if self.output.auto_compile.is_some() {
            "1"
        } else {
            "0"
        };

        HEADER.render(&[
            ("DESTINATION", &GameText(&destination.directory).to_string()),
            (
                "RESOURCE_DESTINATION",
                &GameText(&destination.resources).to_string(),
            ),
            ("AUTO_COMPILE", auto_compile),
        ]) + ";"
    }

    fn footer(&self) -> String {
        let Some(auto_compile) = self.output.auto_compile else {
            return format!("{};", Self::SELF_DELETE);
        };
        let roots: Vec<String> = self
            .output
            .entries
            .iter()
            .map(|path| format!("/{path}"))
            .collect();
        let code = AUTO_COMPILE.render(&[
            ("ROOT_FILE_PATHS", &GameTextList(&roots).to_string()),
            (
                "TEMPORARY",
                &GameText(&self.output.destination.temporary_folder_name).to_string(),
            ),
            (
                "ALLOW_IMPORT",
                if auto_compile.allow_import { "1" } else { "0" },
            ),
        ]);

        format!("{};{code};", Self::SELF_DELETE)
    }
}

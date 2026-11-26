use pulldown_cmark::CodeBlockKind;

use crate::code_highlighter::CodeHighlighter;
use crate::protocol::{Block, Highlight, Token};

/// A code block being read: its fence language unless GreyScript, and its source text.
pub(super) struct CodeBlock {
    language: Option<String>,
    pub(super) text: String,
}

impl CodeBlock {
    /// Code-fence languages read as GreyScript.
    pub(super) const SCRIPT_LANGUAGES: [&str; 2] = ["greyscript", "greybel"];

    pub(super) fn new(kind: &CodeBlockKind<'_>) -> Self {
        let language = match kind {
            CodeBlockKind::Fenced(info) => info.split_whitespace().next(),
            CodeBlockKind::Indented => None,
        };

        Self {
            language: language
                .filter(|language| !Self::SCRIPT_LANGUAGES.contains(language))
                .map(str::to_owned),
            text: String::new(),
        }
    }

    /// The code block: highlighted GreyScript, or plain text in another language.
    pub(super) fn into_block(self, highlighter: &CodeHighlighter) -> Block {
        let text = self.text.trim_end_matches('\n');
        let tokens = match &self.language {
            None => highlighter.code(text),
            Some(_) => vec![Token {
                text: text.to_owned(),
                highlight: Highlight::Plain,
                link: None,
            }],
        };

        Block::Code {
            tokens,
            language: self.language,
        }
    }
}

mod edit;
mod fix_list;
mod index;
mod project;
mod target;
mod text;

use std::fmt::Write as _;

use edit::EditWriter;
use fix_list::FixList;
use greybel_library::Library;
use index::{SymbolIndex, SymbolScope};
pub(in crate::server) use project::CodeProject;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use target::SymbolTarget;
use text::SymbolText;

use crate::server::Server;
use crate::server::request::{OptionalText, RequestError, into_tool_contents};

#[derive(Debug, thiserror::Error)]
pub enum CodeError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("Provide either symbol, or path with line and column.")]
    Target,
    #[error("There is no symbol named \"{0}\".")]
    UnknownSymbol(String),
    #[error("\"{name}\" matches several symbols; use the full name or a position:\n{candidates}")]
    AmbiguousSymbol { name: String, candidates: String },
    #[error("{0} is not a GreyScript file of the project.")]
    UnknownFile(String),
    #[error("{0} is internal to Greybel's library modules; the public ones are {1}.")]
    InternalModule(String, String),
    #[error("\"{0}\" is not a valid name.")]
    InvalidName(String),
    #[error("There is no fix {0}; quick_fixes lists them.")]
    UnknownFix(u32),
    #[error("Nothing at that position can be renamed.")]
    NoRenameTarget,
    #[error("{path} can't be written: {error}")]
    Write { path: String, error: std::io::Error },
}

into_tool_contents!(CodeError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DocumentSymbolsRequest {
    /// GreyScript file, or a Greybel library module such as `greybel:scene`.
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindSymbolRequest {
    /// Part of a symbol's name, ignoring case: `form` finds `App.utils.format`. With a dot it matches the name path: `utils.form`.
    pub query: String,
    /// File and its imports to search in, a Greybel library module such as `greybel:scene`, or a folder of the
    /// project to search; the current folder when absent.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// Include each symbol's source code.
    pub include_code: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CallDirection {
    /// Functions that call the function.
    Callers,
    /// Functions the function calls.
    Callees,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CallHierarchyRequest {
    #[serde(flatten)]
    pub target: SymbolTarget,
    /// `callers` for the functions that call the function, `callees` for the functions it calls.
    pub direction: CallDirection,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenameRequest {
    #[serde(flatten)]
    pub target: SymbolTarget,
    /// The new name.
    pub new_name: String,
    /// List the edits without writing the files.
    pub dry_run: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct QuickFixListRequest {
    /// GreyScript file.
    pub path: String,
    /// One-based line; without it, the fixes of the entire file.
    pub line: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplyFixRequest {
    /// GreyScript file.
    pub path: String,
    /// The line given to quick_fixes, if any.
    pub line: Option<u32>,
    /// The fix's number in the quick_fixes list.
    pub fix: u32,
    /// List the edits without writing the files.
    pub dry_run: Option<bool>,
}

const SYMBOL_LIMIT: usize = 50;
const REFERENCE_LIMIT: usize = 200;

#[tool_router(router = code_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Lists the symbols of a GreyScript file or of a public Greybel library module (`greybel:util`, `greybel:scene`, `greybel:terminal`, `greybel:admin`) as a tree: functions, variables, member assignments such as `App.utils.format`, classes, enums and types, with their types and lines."
    )]
    async fn document_symbols(
        &self,
        Parameters(params): Parameters<DocumentSymbolsRequest>,
    ) -> Result<String, CodeError> {
        let project_path =
            Library::resolve(&params.path).map_or(Some(params.path.as_str()), |_| None);
        let project = CodeProject::open(project_path)?;
        let uri = project.resolve_file(&params.path)?;
        let symbols = project.analyzer().document_symbols(&uri);

        if symbols.is_empty() {
            return Ok("The file defines no symbols.".to_owned());
        }

        let mut text = String::new();

        SymbolText::new(&project).write_tree(&uri, &symbols, 0, &mut text);

        Ok(text)
    }

    #[tool(
        description = "Finds GreyScript symbols of a project and of Greybel's public library modules (`greybel:util`, `greybel:scene`, `greybel:terminal`, `greybel:admin`) by name: each with its kind, full name such as `App.utils.format` or `scene.palette`, type, location and description, and its code with `include_code`, which can show how a library function formats and queues its command."
    )]
    async fn find_symbol(
        &self,
        Parameters(params): Parameters<FindSymbolRequest>,
    ) -> Result<String, CodeError> {
        let library = params.path.as_deref().and_then(Library::resolve);
        let project = CodeProject::open(params.path.as_deref().filter(|_| library.is_none()))?;
        let scope = match params.path.as_deref() {
            Some(path) if library.is_some() || std::path::Path::new(path).is_file() => {
                let uri = project.resolve_file(path)?;

                SymbolScope::File(project.module_files(&uri))
            }
            Some(path) => SymbolScope::Folder(CodeProject::resolve_folder(path)),
            None => SymbolScope::Project,
        };
        let index = SymbolIndex::new(&project);
        let matches = index.search(&params.query, &scope);

        if matches.is_empty() {
            return Ok(format!("No symbol matches \"{}\".", params.query));
        }

        let symbols = SymbolText::new(&project);
        let mut text = String::new();

        for symbol in matches.iter().take(SYMBOL_LIMIT) {
            symbols.write_match(symbol, params.include_code.unwrap_or(false), &mut text);
        }

        if matches.len() > SYMBOL_LIMIT {
            let _ = writeln!(
                text,
                "... {} more; narrow the query or path.",
                matches.len() - SYMBOL_LIMIT
            );
        }

        Ok(text)
    }

    #[tool(
        description = "Lists up to 200 uses of a GreyScript symbol across the project, with their lines, and reports how many more were found. Give the symbol by name, or by path, line and column."
    )]
    async fn find_references(
        &self,
        Parameters(target): Parameters<SymbolTarget>,
    ) -> Result<String, CodeError> {
        let project = target.open_project()?;
        let (uri, position) = target.locate(&project)?;
        let references = project.analyzer().references(&uri, position);

        if references.is_empty() {
            return Ok("No references found.".to_owned());
        }

        let mut text = format!("{} references:\n", references.len());

        for location in references.iter().take(REFERENCE_LIMIT) {
            let _ = writeln!(
                text,
                "{}: {}",
                CodeProject::format_place(&location.uri, location.range.start),
                project.read_line_text(&location.uri, location.range.start.line)
            );
        }

        if references.len() > REFERENCE_LIMIT {
            let _ = writeln!(text, "... {} more.", references.len() - REFERENCE_LIMIT);
        }

        Ok(text)
    }

    #[tool(
        description = "Describes a GreyScript symbol as the editor's hover does: its type or signature, its documentation, and where it is defined. Give the symbol by name, or by path, line and column."
    )]
    async fn describe(
        &self,
        Parameters(target): Parameters<SymbolTarget>,
    ) -> Result<String, CodeError> {
        let project = target.open_project()?;
        let (uri, position) = target.locate(&project)?;
        let analyzer = project.analyzer();
        let Some(hover) = analyzer.hover(&uri, position) else {
            return Ok("No information is available for the symbol at this position.".to_owned());
        };
        let mut text = SymbolText::format_hover_text(&hover);
        let definitions = analyzer.definition(&uri, position);

        if !definitions.is_empty() {
            text.push_str("\n\nDefined at:");

            for location in definitions {
                let _ = write!(
                    text,
                    "\n{}",
                    CodeProject::format_place(&location.uri, location.range.start)
                );
            }
        }

        Ok(text)
    }

    #[tool(
        description = "Lists the functions that directly call a GreyScript function (callers), or that it directly calls (callees), with the call sites. Give the function by name, or by path, line and column."
    )]
    async fn call_hierarchy(
        &self,
        Parameters(params): Parameters<CallHierarchyRequest>,
    ) -> Result<String, CodeError> {
        let project = params.target.open_project()?;
        let (uri, position) = params.target.locate(&project)?;
        let analyzer = project.analyzer();
        let Some(item) = analyzer
            .prepare_call_hierarchy(&uri, position)
            .into_iter()
            .next()
        else {
            return Ok("There is no function there.".to_owned());
        };
        let (calls, heading) = match params.direction {
            CallDirection::Callers => (analyzer.incoming_calls(&uri, position), "Called by"),
            CallDirection::Callees => (analyzer.outgoing_calls(&uri, position), "Calls"),
        };
        let mut text = format!(
            "{} {} at {}\n",
            SymbolText::to_kind_name(item.kind),
            item.name,
            CodeProject::format_place(&item.uri, item.selection_range.start)
        );

        if calls.is_empty() {
            let _ = write!(text, "{heading}: nothing found.");

            return Ok(text);
        }

        let _ = writeln!(text, "{heading}:");

        for call in &calls {
            SymbolText::write_call(&uri, call, params.direction, &mut text);
        }

        Ok(text)
    }

    #[tool(
        description = "Renames a GreyScript symbol and every use of it across the project, including `@param` tags, and writes the files. Give the symbol by name, or by path, line and column; `dry_run` only lists the edits."
    )]
    async fn rename(
        &self,
        Parameters(params): Parameters<RenameRequest>,
    ) -> Result<String, CodeError> {
        let project = params.target.open_project()?;
        let (uri, position) = params.target.locate(&project)?;
        let analyzer = project.analyzer();

        if analyzer.prepare_rename(&uri, position).is_none() {
            return Err(CodeError::NoRenameTarget);
        }

        let edit = analyzer
            .rename(&uri, position, &params.new_name)
            .ok_or_else(|| CodeError::InvalidName(params.new_name.clone()))?;
        let count: usize = edit.changes.values().map(Vec::len).sum();
        let is_dry_run = params.dry_run.unwrap_or(false);
        let mut text = format!(
            "{} {count} occurrences in {} files:\n",
            if is_dry_run {
                "Would rename"
            } else {
                "Renamed"
            },
            edit.changes.len()
        );

        for (file, edits) in &edit.changes {
            for change in edits {
                let _ = writeln!(
                    text,
                    "{}",
                    CodeProject::format_place(file, change.range.start)
                );
            }
        }

        if !is_dry_run {
            EditWriter::new(&project).write(&edit)?;
        }

        Ok(text)
    }

    #[tool(
        description = "Lists the quick fixes the analyzer offers for a GreyScript file's problems, or one line's, as the editor does: such as renaming a misspelled name, adding `self.`, prefixing an unused name with `_`, removing unreachable code or adding an `@ignore` comment. Apply one with apply_fix."
    )]
    async fn quick_fixes(
        &self,
        Parameters(params): Parameters<QuickFixListRequest>,
    ) -> Result<String, CodeError> {
        let project = CodeProject::open(Some(&params.path))?;
        let uri = project.resolve_file(&params.path)?;
        let fixes = FixList::new(&project, &uri, params.line);

        if fixes.actions.is_empty() {
            return Ok("There are no quick fixes.".to_owned());
        }

        Ok(fixes.format_text(&uri))
    }

    #[tool(
        description = "Applies a quick fix by its number in the list `quick_fixes` returns for the same file and line, and returns the edits."
    )]
    async fn apply_fix(
        &self,
        Parameters(params): Parameters<ApplyFixRequest>,
    ) -> Result<String, CodeError> {
        let project = CodeProject::open(Some(&params.path))?;
        let uri = project.resolve_file(&params.path)?;
        let fixes = FixList::new(&project, &uri, params.line);
        let action = (params.fix as usize)
            .checked_sub(1)
            .and_then(|index| fixes.actions.get(index))
            .ok_or(CodeError::UnknownFix(params.fix))?;
        let is_dry_run = params.dry_run.unwrap_or(false);
        let mut text = format!(
            "{} \"{}\":\n",
            if is_dry_run { "Would apply" } else { "Applied" },
            action.title
        );

        for (file, edits) in &action.edit.changes {
            for change in edits {
                let _ = writeln!(
                    text,
                    "{}: {:?}",
                    CodeProject::format_place(file, change.range.start),
                    change.new_text
                );
            }
        }

        if !is_dry_run {
            EditWriter::new(&project).write(&action.edit)?;
        }

        Ok(text)
    }
}

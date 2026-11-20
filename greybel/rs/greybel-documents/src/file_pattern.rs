use globset::{GlobBuilder, GlobMatcher};
use vscode_uri::Uri;

/// Include and exclude globs over paths relative to a workspace folder, such as `**/*.{src,gs,ms}` and
/// `**/{node_modules,.*}/**`. `*` doesn't match `/`.
#[derive(Debug, Clone)]
pub struct FilePattern {
    include: GlobMatcher,
    exclude: Option<GlobMatcher>,
}

impl FilePattern {
    /// `None` when `include` isn't a valid glob; an invalid `exclude` excludes nothing.
    #[must_use]
    pub fn new(include: &str, exclude: Option<&str>) -> Option<Self> {
        Some(Self {
            include: Self::matcher(include)?,
            exclude: exclude.and_then(Self::matcher),
        })
    }

    /// Whether the file at `relative` is included and not excluded.
    #[must_use]
    pub fn includes_file(&self, relative: &str) -> bool {
        self.include.is_match(relative) && !self.is_excluded(relative)
    }

    /// Whether the folder at `relative` is excluded, as `relative` or as `relative/`.
    #[must_use]
    pub fn excludes_folder(&self, relative: &str) -> bool {
        self.is_excluded(relative) || self.is_excluded(&format!("{relative}/"))
    }

    /// Whether `uri` is an included file of one of `folders`: below it, included, and in no excluded folder.
    #[must_use]
    pub fn includes_uri(&self, folders: &[Uri], uri: &Uri) -> bool {
        Self::relative_to(folders, uri).is_some_and(|relative| {
            !self.is_in_excluded_folder(relative) && self.includes_file(relative)
        })
    }

    /// The path of `uri` relative to the first of `folders` it is below, when it is in no excluded folder and,
    /// taken as a folder, not excluded itself.
    #[must_use]
    pub fn searchable_folder<'a>(&self, folders: &[Uri], uri: &'a Uri) -> Option<&'a str> {
        Self::relative_to(folders, uri).filter(|relative| {
            !self.is_in_excluded_folder(relative) && !self.excludes_folder(relative)
        })
    }

    /// The path of `uri` relative to the first of `folders` it is below.
    #[must_use]
    pub fn relative_to<'a>(folders: &[Uri], uri: &'a Uri) -> Option<&'a str> {
        folders
            .iter()
            .find_map(|folder| Self::relative_path(folder, uri))
    }

    fn is_in_excluded_folder(&self, relative: &str) -> bool {
        relative
            .match_indices('/')
            .any(|(index, _)| self.excludes_folder(&relative[..index]))
    }

    /// The path of `uri` relative to `folder`, when `uri` is below it.
    fn relative_path<'a>(folder: &Uri, uri: &'a Uri) -> Option<&'a str> {
        if folder.scheme() != uri.scheme() || folder.authority() != uri.authority() {
            return None;
        }

        let prefix = folder.path().trim_end_matches('/');

        uri.path()
            .strip_prefix(prefix)?
            .strip_prefix('/')
            .filter(|relative| !relative.is_empty())
    }

    fn is_excluded(&self, relative: &str) -> bool {
        self.exclude
            .as_ref()
            .is_some_and(|exclude| exclude.is_match(relative))
    }

    fn matcher(pattern: &str) -> Option<GlobMatcher> {
        GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .ok()
            .map(|glob| glob.compile_matcher())
    }
}

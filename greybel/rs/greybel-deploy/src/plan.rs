use greybel_bundler::{AssetBundle, BuildOutput};

/// A file a session writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployFile {
    /// Absolute, or relative to the session's temporary folder for a temporary file.
    pub path: String,
    pub content: String,
    pub is_temporary: bool,
}

/// Sources a session compiles after writing its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployCompilation {
    /// Absolute paths of the sources.
    pub entries: Vec<String>,
    /// Absolute folder of the programs.
    pub destination: String,
    pub allow_import: bool,
}

/// What a deploy session writes: the assets it checks first and writes when they differ, then the files, then the
/// compilation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeployPlan {
    pub assets: Option<AssetBundle>,
    pub files: Vec<DeployFile>,
    pub compilation: Option<DeployCompilation>,
    /// Absolute folder of the temporary files, which the session deletes at its end.
    pub temporary_folder: Option<String>,
}

impl DeployPlan {
    /// The session that writes `output` and `assets`. With auto-compile the sources are temporary files in the
    /// build's resource folder, where its `import_code` paths point, and the entries are compiled into the build's
    /// folder.
    #[must_use]
    pub fn from_output(output: &BuildOutput, assets: Option<AssetBundle>) -> Self {
        let destination = &output.destination;
        let is_temporary = output.auto_compile.is_some();

        Self {
            assets,
            files: output
                .files
                .iter()
                .map(|file| DeployFile {
                    path: if is_temporary {
                        file.path.clone()
                    } else {
                        format!("{}/{}", output.upload_directory(), file.path)
                    },
                    content: file.code.clone(),
                    is_temporary,
                })
                .collect(),
            compilation: output.auto_compile.map(|auto_compile| DeployCompilation {
                entries: output
                    .entries
                    .iter()
                    .map(|entry| format!("{}/{entry}", destination.resources))
                    .collect(),
                destination: destination.directory.clone(),
                allow_import: auto_compile.allow_import,
            }),
            temporary_folder: is_temporary.then(|| destination.resources.clone()),
        }
    }
}

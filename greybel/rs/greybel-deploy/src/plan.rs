use greybel_bundler::{AssetBundle, BuildOutput};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployFile {
    pub path: String,
    pub content: String,
    pub is_temporary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployCompilation {
    pub entries: Vec<String>,
    pub destination: String,
    pub allow_import: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeployPlan {
    pub assets: Option<AssetBundle>,
    pub files: Vec<DeployFile>,
    pub compilation: Option<DeployCompilation>,
    pub temporary_folder: Option<String>,
}

impl DeployPlan {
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

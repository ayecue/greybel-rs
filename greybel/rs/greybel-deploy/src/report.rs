use greybel_bundler::AssetBundle;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeployReport {
    /// Files written, assets included.
    pub write_count: u32,
    /// Assets that matched their MD5.
    pub match_count: u32,
    /// Paths of the deleted assets, relative to the asset folder.
    pub deletions: Vec<String>,
    /// Paths of the compiled programs.
    pub programs: Vec<String>,
}

impl DeployReport {
    /// Such as `3 written, 22 unchanged, 1 deleted, 1 compiled`.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "{} written, {} unchanged, {} deleted, {} compiled",
            self.write_count,
            self.match_count,
            self.deletions.len(),
            self.programs.len()
        )
    }

    /// The asset counts, such as `Assets: 3 written, 22 unchanged, 1 deleted.`; the written count includes every file.
    #[must_use]
    pub fn describe_assets(&self) -> String {
        format!(
            "Assets: {} written, {} unchanged, {} deleted.",
            self.write_count,
            self.match_count,
            self.deletions.len()
        )
    }

    /// The asset counts and where the assets are, such as
    /// `Assets: 3 written, 22 unchanged, 1 deleted. They are in /root/assets/: maps/e1m1.txt is ...`.
    #[must_use]
    pub fn summarize_assets(&self, assets: &AssetBundle) -> String {
        match assets.files.first() {
            Some(first) => format!(
                "{} They are in {}/: {} is {}.",
                self.describe_assets(),
                assets.ingame_folder,
                first.path,
                assets.ingame_path(first)
            ),
            None => self.describe_assets(),
        }
    }
}

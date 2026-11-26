use greybel_documents::Uri;

use crate::protocol::SourceLocation;

pub(super) trait GameFile {
    fn to_game_path(&self) -> String;
}

impl GameFile for Uri {
    fn to_game_path(&self) -> String {
        self.slash_fs_path()
    }
}

impl SourceLocation {
    pub(super) fn from_game_path(path: &str, line: i32) -> Self {
        Self {
            uri: Uri::file(path).to_string(),
            line: u32::try_from(line).unwrap_or(0),
            character: 1,
        }
    }
}

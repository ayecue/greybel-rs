use std::fmt;

use super::{DeployProgress, DeployStage};

impl fmt::Display for DeployProgress<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.stage {
            DeployStage::Upload => "Sending files to the message hook",
            DeployStage::Allocation => "Opening CodeEditor and Terminal in Grey Hack",
            DeployStage::PreScript => "Creating the folders in Grey Hack",
            DeployStage::FileCreation => "Creating files in Grey Hack",
            DeployStage::PostScript => "Compiling in Grey Hack",
            DeployStage::Cleanup => "Closing CodeEditor and Terminal in Grey Hack",
        })?;

        if self.total > 0 {
            write!(formatter, ": {} of {}", self.count, self.total)?;
        }

        if let Some(path) = &self.path {
            write!(formatter, " ({path})")?;
        }

        Ok(())
    }
}

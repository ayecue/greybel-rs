use std::fmt;

use super::{DeployProgress, DeployReport, DeployStage};

impl fmt::Display for DeployProgress<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.as_deref().unwrap_or_default();

        match self.stage {
            DeployStage::Check => {
                return write!(
                    formatter,
                    "Checked the assets in Grey Hack: {} of {} unchanged",
                    self.count, self.total
                );
            }
            DeployStage::Deletion => return write!(formatter, "Deleted {path} in Grey Hack"),
            DeployStage::CompilationStart => {
                return write!(formatter, "Compiling {path} in Grey Hack");
            }
            DeployStage::CompilationEnd => {
                return write!(formatter, "Compiled {path} in Grey Hack");
            }
            DeployStage::Failure => {
                return write!(
                    formatter,
                    "The deploy script's {path} failed in Grey Hack: {}",
                    self.message.as_deref().unwrap_or_default()
                );
            }
            DeployStage::Completion => {
                formatter.write_str("Deployed into Grey Hack")?;

                if let Some(report) = &self.report {
                    write!(formatter, ": {report}")?;
                }

                return Ok(());
            }
            _ => {}
        }

        formatter.write_str(match self.stage {
            DeployStage::Upload => "Sending files to the message hook",
            DeployStage::Allocation => "Starting the deploy script in Grey Hack",
            DeployStage::PreScript => "Creating the folders in Grey Hack",
            DeployStage::FileCreation => "Creating files in Grey Hack",
            DeployStage::PostScript => "Compiling in Grey Hack",
            DeployStage::Cleanup => "Closing CodeEditor and Terminal in Grey Hack",
            _ => "Writing files in Grey Hack",
        })?;

        if self.total > 0 {
            write!(formatter, ": {} of {}", self.count, self.total)?;
        }

        if !path.is_empty() {
            write!(formatter, " ({path})")?;
        }

        Ok(())
    }
}

impl fmt::Display for DeployReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} written, {} unchanged, {} deleted, {} compiled",
            self.write_count, self.match_count, self.delete_count, self.compile_count
        )
    }
}

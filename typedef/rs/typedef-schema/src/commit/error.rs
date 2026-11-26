use std::path::PathBuf;

use typedef_schema_history::HistoryError as HistoryFileError;

use crate::error::DefinitionError;
use crate::migration::SurveyError;
use crate::versions::VersionHistoryError;

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error(transparent)]
    History(#[from] HistoryFileError),
    #[error("{model}: {description}; commit the history to record it")]
    ModelChange { model: PathBuf, description: String },
    #[error("{model}: {reason}")]
    Model { model: PathBuf, reason: String },
    #[error("{model}: {source}")]
    ModelDefinition {
        model: PathBuf,
        #[source]
        source: DefinitionError,
    },
    #[error("{model}: {source}")]
    Migration {
        model: PathBuf,
        #[source]
        source: Box<SurveyError>,
    },
    #[error(transparent)]
    Versions(#[from] VersionHistoryError),
}

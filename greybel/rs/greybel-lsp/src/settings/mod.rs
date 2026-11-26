mod options;
mod types;

use serde_json::Value;
use typecast_core::ValidatedDecode;
use typecast_json::JsonReader;
use typedef_core::Validation;
pub use types::{
    Dialect, FeatureSwitches, InitializationOptions, InlayHintSwitches, LanguageServerSettings,
};

impl LanguageServerSettings {
    /// The section of the editor's settings the server reads.
    pub const SECTION: &str = "greybel";

    /// The settings of `value`: values are validated, and a record entry whose key the server doesn't know, such as a
    /// diagnostic code of a newer version, is skipped.
    ///
    /// # Errors
    ///
    /// Returns the path, line and column of the first value that isn't a setting.
    pub fn read(value: &Value) -> Result<Self, typecast_json::Error> {
        let text = value.to_string();
        let mut reader = JsonReader::new(text.as_bytes())
            .with_validation(true)
            .with_unknown_record_key_skip(true);
        let mut settings = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;
        settings.source.normalize();

        Ok(settings)
    }
}

impl InitializationOptions {
    /// The options of `value`; `null` or no options are the defaults.
    ///
    /// # Errors
    ///
    /// Returns the path, line and column of the first value that isn't an option.
    pub fn read(value: Option<&Value>) -> Result<Self, typecast_json::Error> {
        let text = match value {
            None | Some(Value::Null) => return Ok(Self::default()),
            Some(value) => value.to_string(),
        };
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(true);
        let options = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(options)
    }

    #[must_use]
    pub const fn to_dialect(&self) -> greybel_core::Dialect {
        match self.dialect {
            Dialect::MiniScript => greybel_core::Dialect::MiniScript,
            Dialect::Greybel => greybel_core::Dialect::Greybel,
            Dialect::GreyScript => greybel_core::Dialect::GreyScript,
        }
    }
}

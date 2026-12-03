use super::Launch;

impl Launch<'_> {
    #[cfg(feature = "program")]
    pub(crate) fn is_pausable(&self) -> bool {
        self.debug || self.pausable.unwrap_or(false)
    }

    /// Absent features enable all; an empty list enables none.
    #[must_use]
    pub fn has_terminal_extension(&self) -> bool {
        self.features
            .as_ref()
            .is_none_or(|features| features.contains(&super::Feature::TerminalExtension))
    }
}

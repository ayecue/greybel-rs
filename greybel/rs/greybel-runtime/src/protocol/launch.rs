use super::Launch;

impl Launch<'_> {
    pub(crate) fn is_pausable(&self) -> bool {
        self.debug || self.pausable.unwrap_or(false)
    }
}

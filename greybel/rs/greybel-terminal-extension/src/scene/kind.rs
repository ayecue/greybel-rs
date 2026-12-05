use crate::SceneKind;

impl SceneKind {
    /// The kind's name in failures.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Level => "level",
            Self::Space => "space",
        }
    }

    /// The names of `kinds` in failures, joined by "or".
    #[must_use]
    pub fn describe_list(kinds: &[Self]) -> String {
        kinds
            .iter()
            .map(|kind| kind.describe())
            .collect::<Vec<_>>()
            .join(" or ")
    }
}

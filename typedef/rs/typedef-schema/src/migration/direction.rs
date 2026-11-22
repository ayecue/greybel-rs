/// The way values convert between consecutive majors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    /// From the older major to the newer.
    Up,
    /// From the newer major to the older.
    Down,
}

impl Direction {
    #[must_use]
    pub fn reverse(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    #[must_use]
    pub fn is_from_newer(self) -> bool {
        self == Self::Down
    }

    /// The prefix of generated conversion names, such as `up_settings`.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

/// A conversion of a value between majors: from its type in one major to its type in the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rewrite<T> {
    pub direction: Direction,
    pub from: T,
    pub to: T,
    /// Whether the types pair up so that the conversion needs no code of its own.
    pub automatic: bool,
}

impl<T> Rewrite<T> {
    /// The rewrite of the value `older` has in the older major and `newer` in the newer one.
    pub fn new(direction: Direction, older: T, newer: T, automatic: bool) -> Self {
        let (from, to) = if direction.is_from_newer() {
            (newer, older)
        } else {
            (older, newer)
        };

        Self {
            direction,
            from,
            to,
            automatic,
        }
    }
}

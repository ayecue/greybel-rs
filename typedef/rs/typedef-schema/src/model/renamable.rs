use super::{Field, Member, Span, TypeDeclaration, Variant};

/// A type, field, variant or member, which may name the item of the previous major it converts from and to.
pub trait Renamable {
    fn name(&self) -> &str;

    fn renames(&self) -> Option<&str>;

    fn span(&self) -> Span;

    /// The name of the item in the previous major: the one it renames, else its own.
    fn previous_name(&self) -> &str {
        self.renames().unwrap_or_else(|| self.name())
    }
}

macro_rules! renamed {
    ($($item:ty),* $(,)?) => {
        $(
            impl Renamable for $item {
                fn name(&self) -> &str {
                    &self.name
                }

                fn renames(&self) -> Option<&str> {
                    self.renames.as_deref()
                }

                fn span(&self) -> Span {
                    self.span
                }
            }
        )*
    };
}

renamed!(TypeDeclaration, Field, Variant, Member);

impl<T: Renamable> Renamable for &T {
    fn name(&self) -> &str {
        (**self).name()
    }

    fn renames(&self) -> Option<&str> {
        (**self).renames()
    }

    fn span(&self) -> Span {
        (**self).span()
    }
}

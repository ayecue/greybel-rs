use crate::position::Span;

/// An `#ifenv` directive: the variable it tests, whether the environment set it, and the branch the parser dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvConditionSite {
    pub name: String,
    pub name_span: Span,
    pub is_truthy: bool,
    /// The source of the branch the condition excluded, absent when it has none.
    pub inactive_span: Option<Span>,
}

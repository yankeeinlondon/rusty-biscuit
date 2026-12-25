//! What a failure tells its author to do next.
//!
//! Every [`MarkdownError`](crate::markdown::MarkdownError) variant declares a
//! [`Remedy`] in one exhaustive table
//! ([`MarkdownError::remedy`](crate::markdown::MarkdownError::remedy)); its
//! status block, its diagnostic record, and the warning it becomes when
//! composition tolerates it all read that one value.

use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::status_block::StatusBlock;

/// The next step of a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remedy {
    /// The one next step: plain text with code spans, lowercase first and
    /// without a closing period, as a record's `hint` carries it.
    Fix(String),
    /// No step the document's author can take, and why.
    None(NoRemedy),
}

/// Why a failure has no [`Remedy::Fix`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoRemedy {
    /// A broken Darkmatter invariant: a defect to report, not a mistake in
    /// the document.
    Internal,
}

impl NoRemedy {
    /// The reason, in plain text: what a record carries as its note and a
    /// status block shows in place of a hint.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Internal => "this is a Darkmatter defect, not a mistake in the document; please report it",
        }
    }
}

impl Remedy {
    /// The fix of `text`.
    pub fn fix(text: impl Into<String>) -> Self {
        Self::Fix(text.into())
    }

    /// The fix's text; `None` for [`Remedy::None`].
    pub fn as_fix(&self) -> Option<&str> {
        match self {
            Self::Fix(text) => Some(text),
            Self::None(_) => None,
        }
    }

    /// The fix's text; `None` for [`Remedy::None`].
    pub fn into_fix(self) -> Option<String> {
        match self {
            Self::Fix(text) => Some(text),
            Self::None(_) => None,
        }
    }

    /// `block` with this remedy: a fix as its hint, a missing one as a
    /// closing note that says why.
    pub(crate) fn apply(&self, block: StatusBlock) -> StatusBlock {
        match self {
            Self::Fix(text) => block.hint(super::remedy_hint(text)),
            Self::None(reason) => block.append_body_line(Prose::new(format!(
                "<dim>Note:</dim> {}",
                super::remedy_hint(reason.reason())
            ))),
        }
    }
}

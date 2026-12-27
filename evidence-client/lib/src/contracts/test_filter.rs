//! A narrowed cell's filter and why it was narrowed.

use crate::canonical::{Json, Object};

/// Why a cell runs part of its tier (`schema.FILTER_KINDS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterKind {
    /// The selected tests read a changed file. Their result does not depend
    /// on the operating system, so another environment's exact-tree run can
    /// prove them.
    TestInput,
    /// The selected tests compile a changed file. Only the environment that
    /// ran them is proven.
    TestCode,
}

impl FilterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TestInput => "test-input",
            Self::TestCode => "test-code",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::TestInput, Self::TestCode].into_iter().find(|kind| kind.as_str() == text)
    }
}

/// The tests a narrowed cell ran, as a nextest expression, and why. Two
/// filters are the same selection only when both agree.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TestFilter {
    pub kind: FilterKind,
    pub expression: String,
}

impl TestFilter {
    pub fn new(kind: FilterKind, expression: impl Into<String>) -> Self {
        Self { kind, expression: expression.into() }
    }

    /// The filter of a plan cell, a coverage row, or an observation's cell;
    /// `None` when it has none, or one that is empty, is not valid Unicode,
    /// or is of an unknown kind. The last three still narrow: ask
    /// [`narrows`] before reading `None` as the whole tier.
    pub fn of(cell: &Object) -> Option<Self> {
        let expression = cell.get("test_filter").and_then(Json::as_str).filter(|filter| !filter.is_empty())?;
        Some(Self::new(kind_of(cell.get("filter_kind"))?, expression))
    }

    /// Writes the filter into an observation's cell. A `test-input` filter is
    /// written without its kind, so its records keep the bytes, and the
    /// identities, they had before there was a second kind.
    pub fn write(&self, cell: &mut Object) {
        cell.insert("test_filter", Json::string(&self.expression));
        if let Some(kind) = self.written_kind() {
            cell.insert("filter_kind", kind);
        }
    }

    /// The `filter_kind` a record spells out; `None` for the kind its absence
    /// already means.
    pub(crate) fn written_kind(&self) -> Option<&'static str> {
        (self.kind != FilterKind::TestInput).then(|| self.kind.as_str())
    }
}

impl std::fmt::Display for TestFilter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:?}", self.expression)?;
        match self.written_kind() {
            Some(kind) => write!(formatter, " ({kind})"),
            None => Ok(()),
        }
    }
}

/// A `filter_kind` as records spell it: absent is `test-input`.
fn kind_of(value: Option<&Json>) -> Option<FilterKind> {
    value.map_or(Some(FilterKind::TestInput), |value| value.as_str().and_then(FilterKind::parse))
}

/// Whether an observation's cell is narrowed at all, including by a filter
/// [`TestFilter::of`] cannot name.
pub fn narrows(cell: &Object) -> bool {
    cell.get("test_filter").and_then(Json::as_json_string).is_some_and(|filter| !filter.is_empty())
}

/// How messages name a selection.
pub(crate) fn spell(filter: Option<&TestFilter>) -> String {
    filter.map_or_else(|| "the whole tier".to_owned(), ToString::to_string)
}

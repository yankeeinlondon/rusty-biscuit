//! The typed form of a directive grammar failure.
//!
//! A directive parser's native error keeps its sentence for `Display` and the
//! compatibility diagnostics. A user event never sends that sentence: it sends
//! the [`DirectiveFailure`] decided at the same place, and the selected
//! template (`directive/malformed`, `shell/malformed`) writes the explanation.

use serde_json::{Map, Value};
use simplified_schema::expression::SyntaxFailure;

/// Which rule of a directive's grammar a line broke.
///
/// [`token`](Self::token) is the event's `failure` fact. A new rule needs its
/// token in every template that declares `failure` for a directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectiveRule {
    /// The directive names nothing to act on.
    MissingTarget,
    /// An option that takes a value is written without one.
    MissingValue,
    /// An option, target, or quoted value is written but empty.
    EmptyValue,
    /// An option the directive does not define.
    UnknownOption,
    /// One option written twice.
    RepeatedOption,
    /// Two options or forms that cannot be combined.
    OptionConflict,
    /// An option that works only beside another one, which is absent.
    RequiresOption,
    /// An option value outside what the option accepts.
    InvalidValue,
    /// A value that must be quoted is written bare.
    UnquotedValue,
    /// Text the grammar has no place for.
    UnexpectedText,
    /// The grammar needs one thing and met another, or the line's end.
    Expected,
    /// A quote, escape, JSON value, or `$(` group that never closes.
    Unterminated,
    /// A form the grammar recognizes and does not support.
    Unsupported,
    /// A `::map`/`::filter` source that is not a dotted variable path.
    InvalidSource,
    /// An expression option whose expression is not valid syntax.
    InvalidExpression,
    /// A `::disclosure` summary holding a hard line break.
    SummaryLineBreak,
    /// A `::disclosure` summary holding a paragraph break or block element.
    SummaryBlock,
    /// A `::disclosure` summary holding another `::disclosure` opener.
    SummaryNested,
    /// A region opener with no closing directive.
    Unclosed,
    /// A closing or separator directive outside the region it belongs to.
    Unopened,
    /// A closer that meets a different open region than the one it closes.
    CrossedClose,
    /// A directive written where it cannot appear.
    Misplaced,
    /// A frontmatter command value shaped as something other than a command.
    InvalidShape,
}

impl DirectiveRule {
    /// The rule's snake_case event token.
    pub fn token(self) -> &'static str {
        match self {
            Self::MissingTarget => "missing_target",
            Self::MissingValue => "missing_value",
            Self::EmptyValue => "empty_value",
            Self::UnknownOption => "unknown_option",
            Self::RepeatedOption => "repeated_option",
            Self::OptionConflict => "option_conflict",
            Self::RequiresOption => "requires_option",
            Self::InvalidValue => "invalid_value",
            Self::UnquotedValue => "unquoted_value",
            Self::UnexpectedText => "unexpected_text",
            Self::Expected => "expected",
            Self::Unterminated => "unterminated",
            Self::Unsupported => "unsupported",
            Self::InvalidSource => "invalid_source",
            Self::InvalidExpression => "invalid_expression",
            Self::SummaryLineBreak => "summary_line_break",
            Self::SummaryBlock => "summary_block",
            Self::SummaryNested => "summary_nested",
            Self::Unclosed => "unclosed",
            Self::Unopened => "unopened",
            Self::CrossedClose => "crossed_close",
            Self::Misplaced => "misplaced",
            Self::InvalidShape => "invalid_shape",
        }
    }
}

/// A broken directive rule and its operands, decided where the parser
/// refuses the line.
///
/// Boxed so the errors that carry one stay small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectiveFailure(Box<DirectiveFacts>);

impl std::ops::Deref for DirectiveFailure {
    type Target = DirectiveFacts;
    fn deref(&self) -> &DirectiveFacts { &self.0 }
}

impl std::ops::DerefMut for DirectiveFailure {
    fn deref_mut(&mut self) -> &mut DirectiveFacts { &mut self.0 }
}

/// The rule and operands of a [`DirectiveFailure`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectiveFacts {
    /// The rule that was broken.
    pub rule: DirectiveRule,
    /// The option or operand the rule concerns, as the grammar names it.
    pub option: Option<String>,
    /// The second option of a conflict.
    pub other: Option<String>,
    /// What the grammar needed here, as a short noun phrase or literal.
    pub expected: Option<String>,
    /// The authored text the rule refused.
    pub found: Option<String>,
    /// The expression rule broken inside an expression option.
    pub syntax: Option<SyntaxFailure>,
}

impl DirectiveFailure {
    /// A failure with no operands.
    pub fn of(rule: DirectiveRule) -> Self {
        Self(Box::new(DirectiveFacts { rule, option: None, other: None, expected: None, found: None, syntax: None }))
    }

    #[allow(missing_docs)]
    pub fn option(mut self, option: impl Into<String>) -> Self {
        self.option = Some(option.into());
        self
    }

    #[allow(missing_docs)]
    pub fn other(mut self, other: impl Into<String>) -> Self {
        self.other = Some(other.into());
        self
    }

    #[allow(missing_docs)]
    pub fn expected(mut self, expected: impl Into<String>) -> Self {
        self.expected = Some(expected.into());
        self
    }

    #[allow(missing_docs)]
    pub fn found(mut self, found: impl Into<String>) -> Self {
        self.found = Some(found.into());
        self
    }

    /// The same failure carrying the expression rule behind it.
    pub fn syntax(mut self, syntax: SyntaxFailure) -> Self {
        self.syntax = Some(syntax);
        self
    }

    /// Writes `failure` and the operands into an event's `detail`.
    ///
    /// The expression rule's own operands replace `expected` and `found`,
    /// which an [`InvalidExpression`](DirectiveRule::InvalidExpression)
    /// failure never sets itself.
    pub fn write_facts(&self, detail: &mut Map<String, Value>) {
        detail.insert("failure".into(), self.rule.token().into());
        let mut put = |key: &str, value: &Option<String>| {
            if let Some(value) = value { detail.insert(key.into(), value.clone().into()); }
        };
        put("option", &self.option);
        put("other_option", &self.other);
        put("expected", &self.expected);
        put("found", &self.found);
        if let Some(syntax) = &self.syntax { write_syntax_facts(syntax, detail); }
    }
}

impl DirectiveFailure {
    /// `detail` with this failure's facts added, for a producer that builds
    /// its detail as one JSON object.
    pub fn with_facts(&self, mut detail: Value) -> Value {
        if let Some(map) = detail.as_object_mut() { self.write_facts(map); }
        detail
    }
}

/// `detail` with an expression syntax failure's facts added.
pub fn with_syntax_facts(syntax: &SyntaxFailure, mut detail: Value) -> Value {
    if let Some(map) = detail.as_object_mut() { write_syntax_facts(syntax, map); }
    detail
}

/// Writes an expression syntax failure as `syntax`, `expected`, and `found`.
pub fn write_syntax_facts(syntax: &SyntaxFailure, detail: &mut Map<String, Value>) {
    detail.insert("syntax".into(), syntax.rule.token().into());
    if let Some(expected) = &syntax.expected { detail.insert("expected".into(), expected.clone().into()); }
    if let Some(found) = &syntax.found { detail.insert("found".into(), found.clone().into()); }
}

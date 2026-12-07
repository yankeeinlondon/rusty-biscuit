//! The typed cause of a function failure: a closed rule and the operands
//! that rule proves, which an `expression/arguments/invalid-value` event
//! sends in place of the failure's native message.

use serde_json::{Map, Value};

/// Which rule a function call broke, or which step of its work failed.
///
/// [`as_str`](Self::as_str) is the `detail.fault` token of the event, so a
/// variant is renamed only together with the event template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FunctionRule {
    /// A handler and its catalog entry disagree, or shared state was lost;
    /// `defect` says which.
    InternalDefect,
    ContextRequired,
    HostRuntimeRequired,
    /// A host's handler refused the call; `host_error` quotes it.
    HostFailed,
    PureOnly,
    EffectInListTemplate,
    ComposeOnly,
    /// A nested composition stopped; `stage` says where.
    NestedFailed,
    RemoteUrl,
    UrlNeedsLabel,
    NotPortable,
    InvalidUrl,
    MarkdownParse,
    ScanFailed,
    InvalidSkillName,
    SchemaUnusable,
    OutOfRange,
    WrongType,
    EmptyValue,
    UnknownOption,
    UnsupportedCombination,
    InvalidIdentifier,
    InvalidQuery,
    NoRemote,
    InvalidDate,
    InvalidDuration,
    Overflow,
    NotNumeric,
    NotFinite,
    DivisionByZero,
    RemainderByZero,
    InvalidAddress,
    /// An ICMP probe could not run; `probe` says why.
    ProbeFailed,
    GitFailed,
    TemplateFailed,
}

impl FunctionRule {
    /// The token an event sends as `detail.fault`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InternalDefect => "internal_defect",
            Self::ContextRequired => "context_required",
            Self::HostRuntimeRequired => "host_runtime_required",
            Self::HostFailed => "host_failed",
            Self::PureOnly => "pure_only",
            Self::EffectInListTemplate => "effect_in_list_template",
            Self::ComposeOnly => "compose_only",
            Self::NestedFailed => "nested_failed",
            Self::RemoteUrl => "remote_url",
            Self::UrlNeedsLabel => "url_needs_label",
            Self::NotPortable => "not_portable",
            Self::InvalidUrl => "invalid_url",
            Self::MarkdownParse => "markdown_parse",
            Self::ScanFailed => "scan_failed",
            Self::InvalidSkillName => "invalid_skill_name",
            Self::SchemaUnusable => "schema_unusable",
            Self::OutOfRange => "out_of_range",
            Self::WrongType => "wrong_type",
            Self::EmptyValue => "empty_value",
            Self::UnknownOption => "unknown_option",
            Self::UnsupportedCombination => "unsupported_combination",
            Self::InvalidIdentifier => "invalid_identifier",
            Self::InvalidQuery => "invalid_query",
            Self::NoRemote => "no_remote",
            Self::InvalidDate => "invalid_date",
            Self::InvalidDuration => "invalid_duration",
            Self::Overflow => "overflow",
            Self::NotNumeric => "not_numeric",
            Self::NotFinite => "not_finite",
            Self::DivisionByZero => "division_by_zero",
            Self::RemainderByZero => "remainder_by_zero",
            Self::InvalidAddress => "invalid_address",
            Self::ProbeFailed => "probe_failed",
            Self::GitFailed => "git_failed",
            Self::TemplateFailed => "template_failed",
        }
    }
}

/// A [`FunctionRule`] and the operands it proves.
///
/// An operand is a value the author wrote, a number, a closed token, a name
/// list, or text quoted from the operating system or a third-party parser
/// under a field named for its source (`os_error`, `parser_message`). It is never
/// a sentence Darkmatter composed: the event template words the rule.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionFault {
    rule: FunctionRule,
    operands: Vec<(&'static str, Value)>,
}

impl FunctionFault {
    #[allow(missing_docs)]
    #[must_use]
    pub fn new(rule: FunctionRule) -> Self {
        Self { rule, operands: Vec::new() }
    }

    /// Adds the operand `field`, which the event template must declare.
    #[must_use]
    pub fn with(mut self, field: &'static str, value: impl Into<Value>) -> Self {
        self.operands.push((field, value.into()));
        self
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn rule(&self) -> FunctionRule {
        self.rule
    }

    /// The operand `field`, when this fault carries it.
    #[must_use]
    pub fn operand(&self, field: &str) -> Option<&Value> {
        self.operands.iter().find(|(name, _)| *name == field).map(|(_, value)| value)
    }

    /// Writes `fault` and every operand into an event's `detail`.
    pub(crate) fn write_facts(&self, detail: &mut Map<String, Value>) {
        detail.insert("fault".to_string(), self.rule.as_str().into());
        for (field, value) in &self.operands {
            detail.insert((*field).to_string(), value.clone());
        }
    }

    /// A handler and its catalog entry disagree about argument `position`
    /// (1-based).
    pub(crate) fn unbound(position: usize) -> Self {
        Self::new(FunctionRule::InternalDefect).with("defect", "argument_unbound").with("position", position as u64)
    }

    /// `parameter` is `value`, outside `minimum..=maximum`; either bound may
    /// be absent.
    pub(crate) fn out_of_range(parameter: &'static str, value: impl Into<Value>, minimum: Option<u64>, maximum: Option<u64>) -> Self {
        let mut fault = Self::new(FunctionRule::OutOfRange).with("parameter", parameter).with("value", value);
        if let Some(minimum) = minimum {
            fault = fault.with("minimum", minimum);
        }
        if let Some(maximum) = maximum {
            fault = fault.with("maximum", maximum);
        }
        fault
    }

    /// `parameter` is empty or blank.
    pub(crate) fn empty(parameter: &'static str) -> Self {
        Self::new(FunctionRule::EmptyValue).with("parameter", parameter)
    }

    /// `parameter` is `value`, which is none of `allowed`.
    pub(crate) fn unknown_option(parameter: &'static str, value: &str, allowed: &[&str]) -> Self {
        Self::new(FunctionRule::UnknownOption).with("parameter", parameter).with("value", value).with("allowed", allowed.to_vec())
    }
}

/// A pure or clock handler's failure: the native message its
/// [`ExpressionError`](super::ExpressionError) displays, and the typed cause
/// its event sends.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FunctionFailure {
    pub(crate) message: String,
    pub(crate) fault: FunctionFault,
}

impl FunctionFailure {
    pub(crate) fn new(message: impl Into<String>, fault: FunctionFault) -> Self {
        Self { message: message.into(), fault }
    }
}

impl std::fmt::Display for FunctionFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

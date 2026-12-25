//! The typed cause of a shell parse failure: a closed grammar rule and the
//! operands it proves, which a `shell/malformed` event sends in place of
//! the parser's native message.

use serde_json::{Map, Value};

/// Which rule of the shell directive, `$( … )` value, or `::shell-block`
/// grammar the authored text breaks.
///
/// [`as_str`](Self::as_str) is the `detail.syntax` token of the event, so a
/// variant is renamed only together with the event template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ShellSyntaxRule {
    /// A failure of another kind reached a parse boundary.
    Unparsed,
    EmptyCommand,
    UnterminatedQuote,
    UnterminatedEscape,
    TrailingBackslash,
    UnterminatedContinuation,
    Pipe,
    Semicolon,
    InputRedirect,
    AppendRedirect,
    RedirectDescriptor,
    ArbitraryRedirect,
    CommandSubstitution,
    MissingCommandAfterOperator,
    MissingCommandBeforeOperator,
    /// A chain operator or redirection where exactly one command is read;
    /// `operator` is the token as written.
    SingleCommandOnly,
    NoCommandAfterOptions,
    OptionArity,
    TimeoutNotInteger,
    TimeoutZero,
    TimeoutNotLast,
    ExitCodeNotInteger,
    /// Interpolated or inserted text changed the command's structure;
    /// `change` says how.
    InterpolationChangedShape,
    InterpolatedTextUnparsed,
    ExecutableFromInterpolation,
    TemplateWithoutPlaceholder,
    TernaryConditionEmpty,
    TernaryMissingColon,
    TernaryBranchShape,
    TernaryNested,
    TernaryConditionUnparsed,
    TernaryBranchUnparsed,
    NoCommand,
    SurvivedExpansion,
    MissingClosingParen,
    NotWholeValue,
    BlockFlagSyntax,
    BlockIdentifierExpected,
    BlockColonForEquals,
    BlockMissingEquals,
    BlockOptionValue,
    BlockUnknownOption,
    BlockPairExpected,
    /// A block's opener and closer do not pair; `pairing` says how.
    BlockPairs,
    NoCacheNotBoolean,
    /// The text after a `$( … )` value; `suffix_failure` says which rule.
    InvalidSuffix,
}

impl ShellSyntaxRule {
    /// The token an event sends as `detail.syntax`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unparsed => "unparsed",
            Self::EmptyCommand => "empty_command",
            Self::UnterminatedQuote => "unterminated_quote",
            Self::UnterminatedEscape => "unterminated_escape",
            Self::TrailingBackslash => "trailing_backslash",
            Self::UnterminatedContinuation => "unterminated_continuation",
            Self::Pipe => "pipe",
            Self::Semicolon => "semicolon",
            Self::InputRedirect => "input_redirect",
            Self::AppendRedirect => "append_redirect",
            Self::RedirectDescriptor => "redirect_descriptor",
            Self::ArbitraryRedirect => "arbitrary_redirect",
            Self::CommandSubstitution => "command_substitution",
            Self::MissingCommandAfterOperator => "missing_command_after_operator",
            Self::MissingCommandBeforeOperator => "missing_command_before_operator",
            Self::SingleCommandOnly => "single_command_only",
            Self::NoCommandAfterOptions => "no_command_after_options",
            Self::OptionArity => "option_arity",
            Self::TimeoutNotInteger => "timeout_not_integer",
            Self::TimeoutZero => "timeout_zero",
            Self::TimeoutNotLast => "timeout_not_last",
            Self::ExitCodeNotInteger => "exit_code_not_integer",
            Self::InterpolationChangedShape => "interpolation_changed_shape",
            Self::InterpolatedTextUnparsed => "interpolated_text_unparsed",
            Self::ExecutableFromInterpolation => "executable_from_interpolation",
            Self::TemplateWithoutPlaceholder => "template_without_placeholder",
            Self::TernaryConditionEmpty => "ternary_condition_empty",
            Self::TernaryMissingColon => "ternary_missing_colon",
            Self::TernaryBranchShape => "ternary_branch_shape",
            Self::TernaryNested => "ternary_nested",
            Self::TernaryConditionUnparsed => "ternary_condition_unparsed",
            Self::TernaryBranchUnparsed => "ternary_branch_unparsed",
            Self::NoCommand => "no_command",
            Self::SurvivedExpansion => "survived_expansion",
            Self::MissingClosingParen => "missing_closing_paren",
            Self::NotWholeValue => "not_whole_value",
            Self::BlockFlagSyntax => "block_flag_syntax",
            Self::BlockIdentifierExpected => "block_identifier_expected",
            Self::BlockColonForEquals => "block_colon_for_equals",
            Self::BlockMissingEquals => "block_missing_equals",
            Self::BlockOptionValue => "block_option_value",
            Self::BlockUnknownOption => "block_unknown_option",
            Self::BlockPairExpected => "block_pair_expected",
            Self::NoCacheNotBoolean => "no_cache_not_boolean",
            Self::BlockPairs => "block_pairs",
            Self::InvalidSuffix => "invalid_suffix",
        }
    }
}

/// A [`ShellSyntaxRule`] and the operands it proves: text the author wrote,
/// a count, or a closed token. Never a sentence; the event template words
/// the rule.
///
/// One pointer wide: it sits inside error variants that must stay small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellSyntax(Box<SyntaxFacts>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct SyntaxFacts {
    rule: ShellSyntaxRule,
    operands: Vec<(&'static str, Value)>,
}

impl ShellSyntax {
    #[allow(missing_docs)]
    #[must_use]
    pub fn of(rule: ShellSyntaxRule) -> Self {
        Self(Box::new(SyntaxFacts { rule, operands: Vec::new() }))
    }

    /// Adds the operand `field`, which the event template must declare.
    #[must_use]
    pub fn with(mut self, field: &'static str, value: impl Into<Value>) -> Self {
        self.0.operands.push((field, value.into()));
        self
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn rule(&self) -> ShellSyntaxRule {
        self.0.rule
    }

    /// The operand `field`, when this failure carries it.
    #[must_use]
    pub fn operand(&self, field: &str) -> Option<&Value> {
        self.0.operands.iter().find(|(name, _)| *name == field).map(|(_, value)| value)
    }

    /// Writes `syntax` and every operand into an event's `detail`.
    pub fn write_facts(&self, detail: &mut Map<String, Value>) {
        detail.insert("syntax".to_string(), self.0.rule.as_str().into());
        for (field, value) in &self.0.operands {
            detail.insert((*field).to_string(), value.clone());
        }
    }
}

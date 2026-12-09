//! Which lifecycle grammar rule an authored stack, item, or action breaks.
//!
//! The parser decides the rule where it refuses the value. An event sends the
//! rule's token and operands; the native `message` beside it is kept for
//! `Display` only and never travels as a fact.

use serde_json::{Map, Value};

/// A closed lifecycle grammar rule. [`token`](Self::token) is the public
/// `detail.rule` value and is part of the event contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ShapeRule {
    LoopType,
    MissingAuthoredSource,
    CancelledNull,
    ActionType,
    ActionVerbCount,
    SetFlag,
    StackType,
    LoopWhen,
    LoopGateMixed,
    LoopGateEmpty,
    ItemType,
    ConditionalDepth,
    BranchEmpty,
    BranchType,
    WhenType,
    LongFormAmongSeveral,
    ItemEmpty,
    BranchWithoutWhen,
    FlagBesideBranches,
    SiblingBesideThen,
    ElseWithoutThen,
    WhenWithoutAction,
    DictionaryBranchKey,
    FlagWithoutAction,
    DuplicateFlag,
    FlagType,
    SetShellInTask,
    InvalidValue,
    MissingParameter,
    UnknownParameter,
    NoOverload,
    SingleString,
    BreakCode,
    BreakReason,
    PrepTargetEmpty,
    PrepTargetType,
    EditFileBlank,
    RetryBackoff,
    DelayType,
    Arity,
    /// A frontmatter `$( … )` value in a document whose `initialize` runs
    /// before any shell is approved; `value` is the command.
    BootstrapShell,
}

impl ShapeRule {
    #[allow(missing_docs)]
    pub fn token(self) -> &'static str {
        match self {
            Self::LoopType => "loop_type",
            Self::MissingAuthoredSource => "missing_authored_source",
            Self::CancelledNull => "cancelled_null",
            Self::ActionType => "action_type",
            Self::ActionVerbCount => "action_verb_count",
            Self::SetFlag => "set_flag",
            Self::StackType => "stack_type",
            Self::LoopWhen => "loop_when",
            Self::LoopGateMixed => "loop_gate_mixed",
            Self::LoopGateEmpty => "loop_gate_empty",
            Self::ItemType => "item_type",
            Self::ConditionalDepth => "conditional_depth",
            Self::BranchEmpty => "branch_empty",
            Self::BranchType => "branch_type",
            Self::WhenType => "when_type",
            Self::LongFormAmongSeveral => "long_form_among_several",
            Self::ItemEmpty => "item_empty",
            Self::BranchWithoutWhen => "branch_without_when",
            Self::FlagBesideBranches => "flag_beside_branches",
            Self::SiblingBesideThen => "sibling_beside_then",
            Self::ElseWithoutThen => "else_without_then",
            Self::WhenWithoutAction => "when_without_action",
            Self::DictionaryBranchKey => "dictionary_branch_key",
            Self::FlagWithoutAction => "flag_without_action",
            Self::DuplicateFlag => "duplicate_flag",
            Self::FlagType => "flag_type",
            Self::SetShellInTask => "set_shell_in_task",
            Self::InvalidValue => "invalid_value",
            Self::MissingParameter => "missing_parameter",
            Self::UnknownParameter => "unknown_parameter",
            Self::NoOverload => "no_overload",
            Self::SingleString => "single_string",
            Self::BreakCode => "break_code",
            Self::BreakReason => "break_reason",
            Self::PrepTargetEmpty => "prep_target_empty",
            Self::PrepTargetType => "prep_target_type",
            Self::EditFileBlank => "edit_file_blank",
            Self::RetryBackoff => "retry_backoff",
            Self::DelayType => "delay_type",
            Self::Arity => "arity",
            Self::BootstrapShell => "bootstrap_shell",
        }
    }
}

/// A broken rule with the operands that vary beneath it. Boxed so the
/// errors that carry one stay small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeFault(Box<ShapeFacts>);

impl std::ops::Deref for ShapeFault {
    type Target = ShapeFacts;
    fn deref(&self) -> &ShapeFacts { &self.0 }
}

impl std::ops::DerefMut for ShapeFault {
    fn deref_mut(&mut self) -> &mut ShapeFacts { &mut self.0 }
}

/// The operands of a [`ShapeFault`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeFacts {
    #[allow(missing_docs)]
    pub rule: ShapeRule,
    /// The key, verb, branch, or operand path the rule is about.
    pub name: Option<String>,
    /// The parameter or key names the rule lists.
    pub names: Vec<String>,
    /// The JSON type of the value found, or the authored value's own
    /// spelling where the rule is about a literal.
    pub actual_type: Option<String>,
    /// The authored literal the rule refuses.
    pub value: Option<String>,
    /// How many verbs, arguments, or nesting levels were written.
    pub count: Option<usize>,
    /// The fewest and most the rule admits; `maximum` is absent when open.
    pub minimum: Option<usize>,
    #[allow(missing_docs)]
    pub maximum: Option<usize>,
    /// The action's accepted signatures, as the grammar displays them.
    pub signatures: Option<String>,
}

impl ShapeFault {
    /// `rule` with no operands.
    pub fn of(rule: ShapeRule) -> Self {
        Self(Box::new(ShapeFacts { rule, name: None, names: Vec::new(), actual_type: None, value: None, count: None, minimum: None, maximum: None, signatures: None }))
    }

    #[allow(missing_docs)]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    #[allow(missing_docs)]
    pub fn names<I: IntoIterator<Item = S>, S: Into<String>>(mut self, names: I) -> Self {
        self.names = names.into_iter().map(Into::into).collect();
        self
    }

    #[allow(missing_docs)]
    pub fn actual_type(mut self, actual: impl Into<String>) -> Self {
        self.actual_type = Some(actual.into());
        self
    }

    #[allow(missing_docs)]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[allow(missing_docs)]
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    #[allow(missing_docs)]
    pub fn bounds(mut self, minimum: usize, maximum: Option<usize>) -> Self {
        self.minimum = Some(minimum);
        self.maximum = maximum;
        self
    }

    #[allow(missing_docs)]
    pub fn signatures(mut self, signatures: impl Into<String>) -> Self {
        self.signatures = Some(signatures.into());
        self
    }

    /// Write `rule` and every operand this fault carries into `detail`.
    pub fn write_facts(&self, detail: &mut Map<String, Value>) {
        detail.insert("rule".into(), self.rule.token().into());
        if let Some(name) = &self.name { detail.insert("subject".into(), name.clone().into()); }
        if !self.names.is_empty() { detail.insert("parameters".into(), self.names.clone().into()); }
        if let Some(actual) = &self.actual_type { detail.insert("actual_type".into(), actual.clone().into()); }
        if let Some(value) = &self.value { detail.insert("value".into(), value.clone().into()); }
        if let Some(count) = self.count { detail.insert("count".into(), count.into()); }
        if let Some(minimum) = self.minimum { detail.insert("minimum".into(), minimum.into()); }
        if let Some(maximum) = self.maximum { detail.insert("maximum".into(), maximum.into()); }
        if let Some(signatures) = &self.signatures { detail.insert("accepted".into(), signatures.clone().into()); }
    }
}

/// Which removed lifecycle spelling was written. [`token`](Self::token) is
/// the public `detail.rule` value; the template writes what replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum RemovedRule {
    Stack,
    /// `action: <verb>`: the verb becomes the key.
    ActionVerb,
    /// `action:` beside `when`.
    ActionGuarded,
    /// `action:` holding anything but one verb name.
    ActionList,
    SayFirst,
    Route,
    /// A communication action's `message` or `sound` payload.
    Payload,
}

impl RemovedRule {
    #[allow(missing_docs)]
    pub fn token(self) -> &'static str {
        match self {
            Self::Stack => "stack",
            Self::ActionVerb => "action_verb",
            Self::ActionGuarded => "action_guarded",
            Self::ActionList => "action_list",
            Self::SayFirst => "say_first",
            Self::Route => "route",
            Self::Payload => "payload",
        }
    }
}

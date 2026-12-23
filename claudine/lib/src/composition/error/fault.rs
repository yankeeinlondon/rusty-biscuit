//! Which rule of a Claudine grammar an authored value breaks.
//!
//! The grammar decides the rule where it refuses the value. An event sends
//! the rule's token and operands under the fact names Darkmatter's lifecycle
//! faults use (`rule`, `subject`, `actual_type`, `value`, `count`), so one
//! template words both; the native `message` beside a fault is for `Display`
//! only and never travels as a fact.

use serde_json::{Map, Value};

/// A closed set of rules. [`token`](Self::token) is the public `detail.rule`
/// value and is part of the event contract.
pub trait Rule: Copy + std::fmt::Debug + PartialEq + Eq {
    #[allow(missing_docs)]
    fn token(self) -> &'static str;
}

/// A broken rule with the operands that vary beneath it. Boxed so the
/// errors that carry one stay small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault<R>(Box<FaultFacts<R>>);

impl<R> std::ops::Deref for Fault<R> {
    type Target = FaultFacts<R>;
    fn deref(&self) -> &FaultFacts<R> { &self.0 }
}

/// The operands of a [`Fault`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultFacts<R> {
    #[allow(missing_docs)]
    pub rule: R,
    /// The key, option, operator, or property the rule is about.
    pub subject: Option<String>,
    /// A second key the rule relates the subject to.
    pub other: Option<String>,
    /// The JSON type of the value found.
    pub actual_type: Option<String>,
    /// The authored or evaluated literal the rule refuses.
    pub value: Option<String>,
    /// The authored expression whose result the rule refuses.
    pub expression: Option<String>,
    /// How many arguments or entries were written, and how many the rule takes.
    pub count: Option<usize>,
    #[allow(missing_docs)]
    pub expected_count: Option<usize>,
    /// The nearest accepted spelling.
    pub suggestion: Option<String>,
    /// Every spelling the rule accepts.
    pub allowed: Vec<String>,
    /// The 1-based list position the rule is about.
    pub item: Option<usize>,
}

#[allow(missing_docs)]
impl<R: Rule> Fault<R> {
    /// `rule` with no operands.
    pub fn of(rule: R) -> Self {
        Self(Box::new(FaultFacts {
            rule, subject: None, other: None, actual_type: None, value: None, expression: None, count: None,
            expected_count: None, suggestion: None, allowed: Vec::new(), item: None,
        }))
    }

    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.0.subject = Some(subject.into());
        self
    }

    pub fn other(mut self, other: impl Into<String>) -> Self {
        self.0.other = Some(other.into());
        self
    }

    pub fn actual_type(mut self, actual: impl Into<String>) -> Self {
        self.0.actual_type = Some(actual.into());
        self
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.0.value = Some(value.into());
        self
    }

    pub fn expression(mut self, expression: impl Into<String>) -> Self {
        self.0.expression = Some(expression.into());
        self
    }

    pub fn counts(mut self, count: usize, expected: usize) -> Self {
        self.0.count = Some(count);
        self.0.expected_count = Some(expected);
        self
    }

    pub fn suggestion(mut self, suggestion: Option<impl Into<String>>) -> Self {
        self.0.suggestion = suggestion.map(Into::into);
        self
    }

    pub fn allowed<I: IntoIterator<Item = S>, S: Into<String>>(mut self, allowed: I) -> Self {
        self.0.allowed = allowed.into_iter().map(Into::into).collect();
        self
    }

    pub fn item(mut self, item: usize) -> Self {
        self.0.item = Some(item);
        self
    }

    /// Write `rule` and every operand this fault carries into `detail`.
    pub fn write_facts(&self, detail: &mut Value) {
        let Some(detail) = detail.as_object_mut() else { return };
        self.write_into(detail);
    }

    fn write_into(&self, detail: &mut Map<String, Value>) {
        detail.insert("rule".into(), self.rule.token().into());
        let texts = [("subject", &self.subject), ("other", &self.other), ("actual_type", &self.actual_type),
            ("value", &self.value), ("expression", &self.expression), ("suggestion", &self.suggestion)];
        for (name, text) in texts {
            if let Some(text) = text { detail.insert(name.into(), text.clone().into()); }
        }
        if let Some(count) = self.count { detail.insert("count".into(), count.into()); }
        if let Some(expected) = self.expected_count { detail.insert("expected_count".into(), expected.into()); }
        if !self.allowed.is_empty() { detail.insert("allowed".into(), self.allowed.clone().into()); }
        if let Some(item) = self.item { detail.insert("item".into(), item.into()); }
    }
}

macro_rules! rules {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident => $token:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[allow(missing_docs)]
        pub enum $name { $($(#[$variant_meta])* $variant),+ }

        impl Rule for $name {
            fn token(self) -> &'static str {
                match self { $(Self::$variant => $token),+ }
            }
        }

        impl $name {
            /// Every rule, for tests that hold the template's `rule` values
            /// equal to this enum.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
        }
    };
}

rules! {
    /// A rule of the `loop:` block grammar, sent by `lifecycle/invalid-value`.
    LoopRule {
        /// `loop` is not a mapping. Darkmatter's lifecycle parser sends the
        /// same token for the same mistake.
        Type => "loop_type",
        ConditionConflict => "loop_condition_conflict",
        ConditionMissing => "loop_condition_missing",
        ConditionEmpty => "loop_condition_empty",
        ConditionType => "loop_condition_type",
        ActionAliases => "loop_action_aliases",
        ActionsType => "loop_actions_type",
        ActionType => "loop_action_type",
        ActionEmpty => "loop_action_empty",
        /// Not `op(…)`, or delimiters and quotes that do not balance.
        ActionSyntax => "loop_action_syntax",
        ActionUnknownOp => "loop_action_unknown_op",
        ActionArity => "loop_action_arity",
        ActionMissingField => "loop_action_missing_field",
        ActionFieldType => "loop_action_field_type",
        ActionFieldEmpty => "loop_action_field_empty",
        MaxType => "loop_max_type",
        MaxZero => "loop_max_zero",
        MaxTooLarge => "loop_max_too_large",
        /// A templated cap nothing resolved before the loop started.
        MaxUnresolved => "loop_max_unresolved",
        MaxResolvedNull => "loop_max_resolved_null",
        MaxResolvedEmpty => "loop_max_resolved_empty",
        MaxResolvedInvalid => "loop_max_resolved_invalid",
        RateLimitType => "loop_rate_limit_type",
        RateLimitValue => "loop_rate_limit_value",
        UnknownKey => "loop_unknown_key",
    }
}

rules! {
    /// A rule a loop action breaks when it runs, sent by
    /// `lifecycle/invalid-value` with `reason: invalid_loop_action`.
    LoopActionRule {
        MergeValueType => "loop_merge_value_type",
        MergeTargetType => "loop_merge_target_type",
        ReservedProperty => "loop_reserved_property",
    }
}

rules! {
    /// A rule of the sequence grammar, sent by `sequence/invalid-type` and
    /// `sequence/not-allowed` beside the `reason` naming the kind of refusal.
    SequenceRule {
        // `sequence_invalid`
        DocumentWithoutFolder => "document_without_folder",
        DocumentWithoutFileName => "document_without_file_name",
        /// The run's `initialize` writes the file before the list is read.
        WrittenBeforeRead => "written_before_read",
        StepType => "step_type",
        SourceLiteralToken => "source_literal_token",
        SourceShellSuffix => "source_shell_suffix",
        NestedSourceCommand => "nested_source_command",
        NestedSourceType => "nested_source_type",
        NestedUnapprovedPrompt => "nested_unapproved_prompt",
        DeferredTargetUnapproved => "deferred_target_unapproved",
        TargetResolvedAtTurn => "target_resolved_at_turn",
        TargetUnresolved => "target_unresolved",
        TaskListUnreadable => "task_list_unreadable",
        ContainerSourceType => "container_source_type",
        /// The task's container or executable is gone from the reread file.
        ChangedBeforePreparation => "changed_before_preparation",
        NestedReferenceUnresolved => "nested_reference_unresolved",
        // `declaration_shape`
        SchemaReferenceEmpty => "schema_reference_empty",
        SchemaUnionEmpty => "schema_union_empty",
        SchemaUnionArm => "schema_union_arm",
        SchemaType => "schema_type",
        TemplateType => "template_type",
        DeclarationNull => "declaration_null",
        // `group_invalid`
        GroupSourceType => "group_source_type",
        GroupLegType => "group_leg_type",
        GroupFailFastType => "group_fail_fast_type",
        GroupMaxParallel => "group_max_parallel",
        GroupVariablesType => "group_variables_type",
        GroupVariableReserved => "group_variable_reserved",
        GroupTasksEmpty => "group_tasks_empty",
        GroupTasksType => "group_tasks_type",
        GroupLegNameMissing => "group_leg_name_missing",
        GroupLegNameDuplicate => "group_leg_name_duplicate",
        // `side_effect_not_effect`
        SideEffectControl => "side_effect_control",
        SideEffectCommunication => "side_effect_communication",
        SideEffectShell => "side_effect_shell",
        SideEffectFunction => "side_effect_function",
        SideEffectEdit => "side_effect_edit",
        SideEffectOther => "side_effect_other",
        // `task_option_invalid`
        LoopOnInlineGroup => "loop_on_inline_group",
        LoopOnGroupReference => "loop_on_group_reference",
        LoopOnSequenceReference => "loop_on_sequence_reference",
        LoopOnPrompt => "loop_on_prompt",
        LoopOnTaskReference => "loop_on_task_reference",
        LoopOnLeafTask => "loop_on_leaf_task",
        LoopOnBodyStep => "loop_on_body_step",
        WhenOnBodyStep => "when_on_body_step",
        OptionOnBodyStep => "option_on_body_step",
        OptionOnTaskReference => "option_on_task_reference",
        OptionNotRead => "option_not_read",
        /// `operation` or `flow` on a `prompt:` that calls a sequence.
        OptionOnSequenceCall => "option_on_sequence_call",
        // `declaration_misplaced`
        DeclarationRootNotList => "declaration_root_not_list",
        DeclarationOnSequenceReference => "declaration_on_sequence_reference",
        DeclarationOnGroup => "declaration_on_group",
        DeclarationOnTaskReference => "declaration_on_task_reference",
        DeclarationOnLeafTask => "declaration_on_leaf_task",
        DeclarationOnBodyStep => "declaration_on_body_step",
        DeclarationOnGroupObject => "declaration_on_group_object",
        /// A value route named a declaration; only `a setter` reaches it today.
        DeclarationFromSetter => "declaration_from_setter",
        // `reference_invalid`
        TargetNotString => "target_not_string",
        TargetType => "target_type",
        ShellType => "shell_type",
        ShellEntryType => "shell_entry_type",
        KindMismatch => "kind_mismatch",
        KindType => "kind_type",
        KindMissing => "kind_missing",
        CatalogGroupsType => "catalog_groups_type",
        TaskWithoutExecutable => "task_without_executable",
        TaskManyExecutables => "task_many_executables",
        RootType => "root_type",
        // `unsupported_construct`, `task_unsupported`
        DirectGroup => "direct_group",
        DirectTask => "direct_task",
        ContainerRecovery => "container_recovery",
        ProxyTargetUnapproved => "proxy_target_unapproved",
        NoPromptRunner => "no_prompt_runner",
    }
}

/// Which removed spelling was written, sent by `lifecycle/removed` as `rule`
/// with its operands; the template writes what replaces it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovedSpelling {
    /// A spelling Darkmatter's lifecycle grammar removed.
    Lifecycle {
        #[allow(missing_docs)]
        rule: darkmatter::lifecycle::error::RemovedRule,
        /// The verb the spelling named or sat under.
        action: Option<String>,
    },
    /// A retired name whose replacement is another name to read.
    Renamed {
        /// The name that replaces it, such as `seq.run_id`.
        replacement: String,
    },
    /// `fail_fast` on a `loop:` block.
    LoopFailFast,
    /// A container event beside a task that references its container.
    ReferencedContainerEvent,
    /// A key Claudine's shipped sequence schemas declare `removed(…)`.
    SequenceKey {
        /// Which object held the key: `task`, `group`, or `root`.
        owner: &'static str,
        /// The value written, when it selects more specific advice.
        value: Option<String>,
    },
}

impl RemovedSpelling {
    /// Write `rule` and the spelling's operands into `detail`.
    pub fn write_facts(&self, detail: &mut Value) {
        match self {
            Self::Lifecycle { rule, action } => {
                detail["rule"] = rule.token().into();
                if let Some(action) = action { detail["action"] = action.clone().into(); }
            }
            Self::Renamed { replacement } => {
                detail["rule"] = "renamed".into();
                detail["replacement"] = replacement.clone().into();
            }
            Self::LoopFailFast => detail["rule"] = "loop_fail_fast".into(),
            Self::ReferencedContainerEvent => detail["rule"] = "referenced_container_event".into(),
            Self::SequenceKey { owner, value } => {
                detail["rule"] = "sequence_key".into();
                detail["owner"] = (*owner).into();
                if let Some(value) = value { detail["value"] = value.clone().into(); }
            }
        }
    }
}

/// Which read of a `proxy` target produced no lifecycle surface. Sent by
/// `lifecycle/failed` as `stage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyBootstrapStage {
    /// The frontmatter-only read made before the target's `initialize`.
    BootstrapRead,
    /// The reread made after the target's `initialize` ran.
    StabilizedReread,
}

impl ProxyBootstrapStage {
    #[allow(missing_docs)]
    pub fn token(self) -> &'static str {
        match self {
            Self::BootstrapRead => "bootstrap_read",
            Self::StabilizedReread => "stabilized_reread",
        }
    }

    /// The native wording of what the read failed to produce.
    pub fn reason(self) -> &'static str {
        match self {
            Self::BootstrapRead => "canonical preparation returned no lifecycle surface for the bootstrap read",
            Self::StabilizedReread => "canonical preparation returned no lifecycle surface for the stabilized reread",
        }
    }
}

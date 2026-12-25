//! The typed verdict of a SimplifiedSchema grammar failure.
//!
//! A [`SchemaError::Grammar`](crate::SchemaError::Grammar) keeps its native
//! `message` for `Display`; a host that words the failure itself reads the
//! [`GrammarFault`] beside it: which rule of the grammar was broken, in which
//! construct, and the operands as written.

/// Which rule of the type-string or declaration grammar a failure broke.
///
/// Two failures share a rule only when the same kind of edit repairs them;
/// [`GrammarFault::construct`] and the operands tell the place and the
/// values apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GrammarRule {
    /// A token other than the ones `expected` there (`found`, absent at the
    /// end of the text).
    Unexpected,
    /// A delimiter was opened and never closed (`expected` is the closer).
    Unclosed,
    /// The construct lacks a part it needs (`expected` names the part).
    Missing,
    /// `option` takes `limit` arguments and was given `count`.
    ArgumentCount,
    /// `option` is a flag and was given arguments.
    NoArguments,
    /// `option` needs arguments and was written bare or empty.
    MissingArguments,
    /// `option` is no constraint the grammar knows.
    UnknownOption,
    /// `option` exists but does not apply to `type_name` (`other` is the type
    /// that owns it, when it belongs to one).
    OptionNotValid,
    /// `option` is written after the first `;` of its list.
    OptionOrder,
    /// An argument of `option` is not the kind it takes (`expected`, `found`).
    InvalidArgument,
    /// `name` is declared twice in the construct.
    Duplicate,
    /// `option` cannot be combined with `other` in one list.
    Conflict,
    /// A required element or parameter follows an optional one.
    RequiredAfterOptional,
    /// A spread or rest parameter is not the last, or is repeated.
    NotLast,
    /// `?` is written where nothing can be optional.
    OptionalNotAllowed,
    /// A `|` union stands where one type is needed.
    UnionNotAllowed,
    /// The construct does not take `inner`.
    NotAllowed,
    /// The construct nests deeper than `limit`.
    NestingLimit,
    /// `found` is not a value the construct can hold.
    InvalidValue,
    /// A `{{ … }}` slot stands at `position`, which takes none.
    SlotPosition,
    /// `option` was removed from the language (`expected` is its replacement).
    Removed,
    /// A composition operand names the built-in `type_name`.
    BuiltInType,
    /// `found` is not a valid expression.
    InvalidExpression,
    /// The YAML value is `actual_type`; the construct takes `expected`.
    WrongShape,
    /// `narrows` on a function whose return type is not `boolean`.
    NarrowsReturns,
    /// `narrows` names `name`, which the function does not declare.
    NarrowsUnknownParameter,
    /// `narrows` names the rest parameter `name`.
    NarrowsRestParameter,
    /// A `true-iff` fact names `found`, which is no bare value family.
    NarrowsFamily,
    /// One overload declares `narrows` and another does not.
    NarrowsMissingOverload,
    /// Two overloads declare different `narrows` facts.
    NarrowsDifferingOverloads,
}

impl GrammarRule {
    /// The snake_case token hosts publish.
    pub fn token(self) -> &'static str {
        match self {
            Self::Unexpected => "unexpected",
            Self::Unclosed => "unclosed",
            Self::Missing => "missing",
            Self::ArgumentCount => "argument_count",
            Self::NoArguments => "no_arguments",
            Self::MissingArguments => "missing_arguments",
            Self::UnknownOption => "unknown_option",
            Self::OptionNotValid => "option_not_valid",
            Self::OptionOrder => "option_order",
            Self::InvalidArgument => "invalid_argument",
            Self::Duplicate => "duplicate",
            Self::Conflict => "conflict",
            Self::RequiredAfterOptional => "required_after_optional",
            Self::NotLast => "not_last",
            Self::OptionalNotAllowed => "optional_not_allowed",
            Self::UnionNotAllowed => "union_not_allowed",
            Self::NotAllowed => "not_allowed",
            Self::NestingLimit => "nesting_limit",
            Self::InvalidValue => "invalid_value",
            Self::SlotPosition => "slot_position",
            Self::Removed => "removed",
            Self::BuiltInType => "built_in_type",
            Self::InvalidExpression => "invalid_expression",
            Self::WrongShape => "wrong_shape",
            Self::NarrowsReturns => "narrows_returns",
            Self::NarrowsUnknownParameter => "narrows_unknown_parameter",
            Self::NarrowsRestParameter => "narrows_rest_parameter",
            Self::NarrowsFamily => "narrows_family",
            Self::NarrowsMissingOverload => "narrows_missing_overload",
            Self::NarrowsDifferingOverloads => "narrows_differing_overloads",
        }
    }

    /// Every rule, for a host that declares the published tokens.
    pub const ALL: [Self; 30] = [
        Self::Unexpected,
        Self::Unclosed,
        Self::Missing,
        Self::ArgumentCount,
        Self::NoArguments,
        Self::MissingArguments,
        Self::UnknownOption,
        Self::OptionNotValid,
        Self::OptionOrder,
        Self::InvalidArgument,
        Self::Duplicate,
        Self::Conflict,
        Self::RequiredAfterOptional,
        Self::NotLast,
        Self::OptionalNotAllowed,
        Self::UnionNotAllowed,
        Self::NotAllowed,
        Self::NestingLimit,
        Self::InvalidValue,
        Self::SlotPosition,
        Self::Removed,
        Self::BuiltInType,
        Self::InvalidExpression,
        Self::WrongShape,
        Self::NarrowsReturns,
        Self::NarrowsUnknownParameter,
        Self::NarrowsRestParameter,
        Self::NarrowsFamily,
        Self::NarrowsMissingOverload,
        Self::NarrowsDifferingOverloads,
    ];

    /// A fault of this rule in `construct`.
    pub fn at(self, construct: GrammarConstruct) -> Box<GrammarFault> {
        Box::new(GrammarFault { construct: Some(construct), ..GrammarFault::new(self) })
    }

    /// A fault of this rule about the constraint or keyword `option`.
    pub fn option(self, option: impl Into<String>) -> Box<GrammarFault> {
        Box::new(GrammarFault { option: Some(option.into()), ..GrammarFault::new(self) })
    }
}

macro_rules! constructs {
    ($($variant:ident => $token:literal),+ $(,)?) => {
        /// The part of the language a [`GrammarFault`] was found in, or the
        /// part a construct refuses ([`GrammarFault::inner`]).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum GrammarConstruct { $(#[allow(missing_docs)] $variant),+ }

        impl GrammarConstruct {
            /// The snake_case token hosts publish.
            pub fn token(self) -> &'static str {
                match self { $(Self::$variant => $token),+ }
            }

            /// Every construct, for a host that declares the published tokens.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
        }
    };
}

constructs! {
    TypeExpression => "type_expression",
    TypeName => "type_name",
    Union => "union",
    Group => "group",
    List => "list",
    Tuple => "tuple",
    TupleSpread => "tuple_spread",
    Function => "function",
    Parameters => "parameters",
    RestParameter => "rest_parameter",
    Returns => "returns",
    Narrows => "narrows",
    Category => "category",
    Operands => "operands",
    Example => "example",
    InlineExample => "inline_example",
    InlineObject => "inline_object",
    Composition => "composition",
    Extends => "extends",
    PatternKey => "pattern_key",
    Description => "description",
    ConstraintList => "constraint_list",
    AlphanumericOptions => "alphanumeric_options",
    EnumMembers => "enum_members",
    Literal => "literal",
    Default => "default",
    ArgumentList => "argument_list",
    Import => "import",
    Slot => "slot",
    PropertyDeclaration => "property_declaration",
    Suggest => "suggest",
    QuotedString => "quoted_string",
    Name => "name",
    Root => "root",
    RootUnion => "root_union",
    PropertyUnion => "property_union",
    PropertyValue => "property_value",
    PropertyMap => "property_map",
    PropertyName => "property_name",
    TypesTable => "types_table",
    ObjectDescription => "object_description",
    RemovedDeclaration => "removed_declaration",
    AdviseUnknownKeys => "advise_unknown_keys",
    KeyAdviceScope => "key_advice_scope",
    ConstraintsBlock => "constraints_block",
    SchemaObject => "schema_object",
    Overload => "overload",
    Pattern => "pattern",
}

/// A grammar failure as facts: the rule, where it was broken, and the
/// operands as the author wrote them. An operand the rule does not use is
/// `None` (or empty); none of them is a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GrammarFault {
    pub rule: GrammarRule,
    pub construct: Option<GrammarConstruct>,
    /// What the construct refuses ([`GrammarRule::NotAllowed`]).
    pub inner: Option<GrammarConstruct>,
    /// The type keyword the rule is about.
    pub type_name: Option<String>,
    /// The constraint or keyword the rule is about.
    pub option: Option<String>,
    /// The second option of a conflict, or the type that owns `option`.
    pub other: Option<String>,
    /// The declared name the rule is about (parameter, property, key).
    pub name: Option<String>,
    /// What the grammar takes at the failing place: symbols (`,`, `)`), or
    /// the snake_case kind of the missing or required part.
    pub expected: Vec<String>,
    /// The rejected text as written.
    pub found: Option<String>,
    /// How many were written.
    pub count: Option<u64>,
    /// How many the grammar takes.
    pub limit: Option<u64>,
    /// The YAML kind written where the grammar takes another.
    pub actual_type: Option<String>,
    /// Where a refused slot stands (a [`SlotPosition`] token).
    ///
    /// [`SlotPosition`]: crate::simplified::grammar::SlotPosition
    pub position: Option<&'static str>,
}

impl GrammarFault {
    /// A fault of `rule` with no operands.
    pub fn new(rule: GrammarRule) -> Self {
        Self {
            rule,
            construct: None,
            inner: None,
            type_name: None,
            option: None,
            other: None,
            name: None,
            expected: Vec::new(),
            found: None,
            count: None,
            limit: None,
            actual_type: None,
            position: None,
        }
    }

    #[allow(missing_docs)]
    pub fn at(mut self: Box<Self>, construct: GrammarConstruct) -> Box<Self> {
        self.construct = Some(construct);
        self
    }

    /// Marks the fault as found on a `[]` list when `is_list` holds.
    pub fn list(mut self: Box<Self>, is_list: bool) -> Box<Self> {
        if is_list {
            self.construct = Some(GrammarConstruct::List);
        }
        self
    }

    #[allow(missing_docs)]
    pub fn inner(mut self: Box<Self>, inner: GrammarConstruct) -> Box<Self> {
        self.inner = Some(inner);
        self
    }

    #[allow(missing_docs)]
    pub fn ty(mut self: Box<Self>, type_name: impl Into<String>) -> Box<Self> {
        self.type_name = Some(type_name.into());
        self
    }

    #[allow(missing_docs)]
    pub fn opt(mut self: Box<Self>, option: impl Into<String>) -> Box<Self> {
        self.option = Some(option.into());
        self
    }

    #[allow(missing_docs)]
    pub fn other(mut self: Box<Self>, other: impl Into<String>) -> Box<Self> {
        self.other = Some(other.into());
        self
    }

    #[allow(missing_docs)]
    pub fn name(mut self: Box<Self>, name: impl Into<String>) -> Box<Self> {
        self.name = Some(name.into());
        self
    }

    #[allow(missing_docs)]
    pub fn expects(mut self: Box<Self>, expected: &[&str]) -> Box<Self> {
        self.expected = expected.iter().map(|item| (*item).to_string()).collect();
        self
    }

    #[allow(missing_docs)]
    pub fn found(mut self: Box<Self>, found: impl Into<String>) -> Box<Self> {
        self.found = Some(found.into());
        self
    }

    #[allow(missing_docs)]
    pub fn count(mut self: Box<Self>, count: usize) -> Box<Self> {
        self.count = Some(count as u64);
        self
    }

    #[allow(missing_docs)]
    pub fn limit(mut self: Box<Self>, limit: usize) -> Box<Self> {
        self.limit = Some(limit as u64);
        self
    }

    #[allow(missing_docs)]
    pub fn actual(mut self: Box<Self>, actual_type: impl Into<String>) -> Box<Self> {
        self.actual_type = Some(actual_type.into());
        self
    }

    #[allow(missing_docs)]
    pub fn position(mut self: Box<Self>, position: &'static str) -> Box<Self> {
        self.position = Some(position);
        self
    }
}

impl From<GrammarRule> for Box<GrammarFault> {
    fn from(rule: GrammarRule) -> Self {
        Box::new(GrammarFault::new(rule))
    }
}

/// The YAML kind of `value` as a fault operand.
pub(crate) fn yaml_kind(value: &serde_yaml_ng::Value) -> &'static str {
    use serde_yaml_ng::Value;
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Sequence(_) => "sequence",
        Value::Mapping(_) => "mapping",
        Value::Tagged(_) => "tagged",
    }
}

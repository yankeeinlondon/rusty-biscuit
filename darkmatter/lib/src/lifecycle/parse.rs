const REMOVED_VALIDATION_KEYS: &[(&str, &str)] = &[
    (
        "pre_checks",
        "use the `initialize` or `start` lifecycle stack instead",
    ),
    (
        "post_checks",
        "use the `success` or `finalize` lifecycle stack instead",
    ),
    (
        "handle",
        "use a lifecycle `shell` action or other lifecycle action instead",
    ),
    (
        "deviate",
        "use a lifecycle `shell` action plus a recovery action (`retry`, `resume`, etc.) instead",
    ),
];

/// Prefix used for subject-specific handler keys that are also removed.
const HANDLE_PREFIX: &str = "handle_";

/// Scan frontmatter top-level keys for removed validation/handler DSL keys.
///
/// Returns the lexicographically first removed key found together with its
/// replacement guidance. This is called from composition preparation before
/// lifecycle event blocks are parsed so the diagnostic names the removed DSL
/// key rather than falling through to generic unknown-field handling.
pub fn scan_removed_validation_keys(
    frontmatter: &serde_json::Value,
) -> Option<(String, &'static str)> {
    let obj = frontmatter.as_object()?;
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort_unstable();
    for key in keys {
        if let Some((_, replacement)) = REMOVED_VALIDATION_KEYS.iter().find(|(k, _)| *k == key) {
            return Some((key.to_string(), *replacement));
        }
        if let Some(suffix) = key.strip_prefix(HANDLE_PREFIX) {
            if !suffix.is_empty() {
                return Some((
                    key.to_string(),
                    "use the `blocked` or `failure` lifecycle recovery actions instead",
                ));
            }
        }
    }
    None
}

/// What the lifecycle parser needs from its caller.
///
/// The parser names no host runtime type, so the catalog it checks literal
/// `effect` names against is supplied here (a host such as Claudine passes
/// its sound-effect catalog). The check, its error
/// ([`LifecycleError::LifecycleUnknownEffect`]), and its timing (parse time,
/// literal names only) are the caller's guarantee; a `{{ … }}` name is checked
/// when the event resolves it.
pub struct LifecycleParseOptions<'a> {
    /// Whether a literal `effect` name is in the effect catalog.
    pub is_known_effect: &'a dyn Fn(&str) -> bool,
    /// The authored frontmatter, whose retained mapping order gives a `set:`
    /// mapping its authored key order. `None` falls back to sorted order.
    pub authored: Option<&'a crate::markdown::Frontmatter>,
    /// The authored counterpart of the value being parsed, when that value
    /// was completed by a schema first: the frontmatter for
    /// [`parse_lifecycle_config_with`], the `loop:` object for
    /// [`parse_loop_concerns_with`]. `None` means the parsed value is itself
    /// authored.
    ///
    /// Completion fills every missing or `null` `no_error` with its default,
    /// `false`, beside and inside actions alike. Only a flag written here,
    /// non-null, counts as authored: it alone can conflict with another
    /// placement, sit beside `then`, or meet `set`. A filled `false` is the
    /// omitted flag. Key order still comes from [`Self::authored`].
    pub authored_values: Option<&'a serde_json::Value>,
    /// What a verb outside the lifecycle verb inventory becomes.
    pub unknown_verbs: UnknownVerbPolicy,
    /// The host's events: which frontmatter keys are lifecycle stacks, and
    /// which Darkmatter spellings the host renamed.
    pub registry: &'a EventRegistry,
}

/// How the parser treats a verb key it does not know.
///
/// Known verbs and the `when`/`then`/`else` structure validate identically
/// under both policies; only an unknown verb's treatment differs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum UnknownVerbPolicy {
    /// Reject it with [`LifecycleError::LifecycleUnknownVerb`]: a closed
    /// profile whose every verb is executable.
    #[default]
    Reject,
    /// Keep it as an opaque [`IgnoredAction`] holding only its name and
    /// authored path. Its operand is never parsed, evaluated, or scanned, so
    /// a profile that does not run lifecycle stacks can still read a document
    /// written for one that does.
    Ignore,
    /// [`Self::Ignore`], and the listed verbs of the inventory too: the
    /// profile of a host that runs stacks but provides no service for these
    /// verbs (another host's `say`, `retry`, …). Every other verb parses and
    /// validates as under [`Self::Reject`].
    IgnoreUnprovided(VerbList),
}

impl UnknownVerbPolicy {
    /// Whether `verb` becomes an opaque [`IgnoredAction`] under this policy.
    /// `set` is never ignored.
    pub fn ignores(&self, verb: &str) -> bool {
        if verb == "set" {
            return false;
        }
        match self {
            Self::Reject => false,
            Self::Ignore => !is_known_lifecycle_verb(verb),
            Self::IgnoreUnprovided(unprovided) => !is_known_lifecycle_verb(verb) || unprovided.contains(verb),
        }
    }
}

/// The verbs of [`UnknownVerbPolicy::IgnoreUnprovided`]: a compiled host's
/// static list, or a list read at runtime and owned by every policy that
/// shares it. Equality compares the verbs in order.
#[derive(Debug, Clone)]
pub enum VerbList {
    Static(&'static [&'static str]),
    Shared(std::sync::Arc<[String]>),
}

impl VerbList {
    /// The verbs, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        let (statics, owned): (&[&str], &[String]) = match self {
            Self::Static(verbs) => (verbs, &[]),
            Self::Shared(verbs) => (&[], verbs),
        };
        statics.iter().copied().chain(owned.iter().map(String::as_str))
    }

    /// Whether `verb` is listed.
    pub fn contains(&self, verb: &str) -> bool {
        self.iter().any(|listed| listed == verb)
    }
}

impl PartialEq for VerbList {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Eq for VerbList {}

impl From<&'static [&'static str]> for VerbList {
    fn from(verbs: &'static [&'static str]) -> Self {
        Self::Static(verbs)
    }
}

impl<const N: usize> From<&'static [&'static str; N]> for VerbList {
    fn from(verbs: &'static [&'static str; N]) -> Self {
        Self::Static(verbs)
    }
}

impl From<std::sync::Arc<[String]>> for VerbList {
    fn from(verbs: std::sync::Arc<[String]>) -> Self {
        Self::Shared(verbs)
    }
}

impl From<Vec<String>> for VerbList {
    fn from(verbs: Vec<String>) -> Self {
        Self::Shared(verbs.into())
    }
}

/// Conditionals nest at most this deep. The limit lives only in the parser.
const MAX_CONDITIONAL_DEPTH: usize = 5;

/// The `loop:` keys the looping parser owns. Every other key of a `loop:`
/// block is a lifecycle concern. `fail_fast` stays here although it is
/// removed: the looping parser owns its typed rejection.
pub const LOOP_ITERATION_KEYS: &[&str] = &[
    "while",
    "until",
    "action",
    "actions",
    "max",
    "fail_fast",
    "on_rate_limit",
];

/// Parse every lifecycle stack of `frontmatter`.
///
/// Every event and the `loop:` block's lifecycle concerns parse into an
/// ordered [`LifecycleNode`] stack on [`LifecycleConfig::stacks`]. Literal
/// `effect` names are checked against `options.is_known_effect` here, so an
/// unknown name fails before anything runs.
///
/// ## Errors
///
/// The [`LifecycleError`] authoring family: shape violations
/// ([`LifecycleError::LifecycleStackInvalidShape`]), removed spellings
/// ([`LifecycleError::RemovedGrammar`]), unknown verbs (under
/// [`UnknownVerbPolicy::Reject`]) or parameters, directive placement and
/// order, and [`LifecycleError::LifecycleUnknownEffect`].
pub fn parse_lifecycle_config_with(
    frontmatter: &serde_json::Value,
    source_file: &Path,
    options: &LifecycleParseOptions<'_>,
) -> Result<LifecycleConfig, LifecycleError> {
    crate::note_work!(LifecycleConfigParse);
    let Some(fm_obj) = frontmatter.as_object() else {
        return Ok(LifecycleConfig::default());
    };
    let document_order = options.authored.map_or_else(AuthoredOrder::default, |frontmatter| {
        AuthoredOrder::at_root(std::sync::Arc::new(frontmatter.mapping_orders().clone()))
    });

    let document_source = AuthoredSource::from_option(options.authored_values);

    refuse_renamed_events(fm_obj, source_file, options.registry)?;
    let mut config = LifecycleConfig::default();
    for signal in [
        LifecycleSignal::Initialize,
        LifecycleSignal::Start,
        LifecycleSignal::Success,
        LifecycleSignal::Blocked,
        LifecycleSignal::Failure,
        LifecycleSignal::Finalize,
        LifecycleSignal::Cancelled,
    ] {
        let Some(event) = options.registry.name_of(signal) else {
            continue;
        };
        let Some(value) = fm_obj.get(event) else {
            continue;
        };
        if signal == LifecycleSignal::Cancelled && value.is_null() {
            return Err(shape_error(source_file, &LifecyclePath::root(event),
                "`cancelled` must be a stack; use `[]` for an empty cancellation opt-in".to_string(),
                ShapeFault::of(ShapeRule::CancelledNull)));
        }
        let parser = StackParser {
            signal,
            source_file,
            options,
        };
        let nodes = parser.parse_stack(
            value,
            &LifecyclePath::root(event),
            &document_order.child(event),
            document_source.child(event),
        )?;
        if signal == LifecycleSignal::Initialize {
            refuse_initialize_shells(&nodes, source_file)?;
        }
        refuse_undeclared_action_types(&nodes, signal, source_file, options.registry)?;
        *config.stack_mut(signal) = nodes;
        if signal == LifecycleSignal::Cancelled {
            config.cancelled_declared = true;
        }
    }

    if let Some(loop_key) = options.registry.name_of(LifecycleSignal::Loop)
        && let Some(loop_value) = fm_obj.get(loop_key)
        && !loop_value.is_null()
    {
        let Some(loop_obj) = loop_value.as_object() else {
            return Err(LifecycleError::LifecycleInvalid {
                property: loop_key.to_string(),
                message: format!("`{loop_key}` must be an object, got {}", json_type_name(loop_value)),
                source_file: source_file.to_path_buf(),
                unknown_field: None,
                expected_fields: Vec::new(),
                fault: ShapeFault::of(ShapeRule::LoopType).actual_type(json_type_name(loop_value)),
            });
        };
        let parser = StackParser {
            signal: LifecycleSignal::Loop,
            source_file,
            options,
        };
        config.stacks.loop_gate = parser.parse_loop_concerns(
            loop_obj,
            &LifecyclePath::root(loop_key),
            &document_order.child(loop_key),
            document_source.child(loop_key),
        )?;
    }

    Ok(config)
}

/// Parse the lifecycle concerns of a `loop:` block authored at `property`
/// (`loop`, `tasks[2].loop`): the same grammar a document's `loop:` has.
pub fn parse_loop_concerns_with(
    loop_obj: &serde_json::Map<String, serde_json::Value>,
    source_file: &Path,
    property: &str,
    authored: &AuthoredOrder,
    options: &LifecycleParseOptions<'_>,
) -> Result<Vec<LifecycleNode>, LifecycleError> {
    let parser = StackParser {
        signal: LifecycleSignal::Loop,
        source_file,
        options,
    };
    parser.parse_loop_concerns(
        loop_obj,
        &LifecyclePath::root(property),
        authored,
        AuthoredSource::from_option(options.authored_values),
    )
}

/// Under a host that renamed `composed` or `failed`, the Darkmatter spelling
/// is an error naming the host's, checked before any stack parses.
fn refuse_renamed_events(
    frontmatter: &serde_json::Map<String, serde_json::Value>,
    source_file: &Path,
    registry: &EventRegistry,
) -> Result<(), LifecycleError> {
    for event in CoreEvent::ALL {
        let authored = event.darkmatter_name();
        if !frontmatter.contains_key(authored) {
            continue;
        }
        if let KeyResolution::Renamed { authored, replacement } = registry.resolve_key(authored) {
            return Err(LifecycleError::LifecycleRenamedEvent {
                source_path: source_file.to_path_buf(),
                authored,
                replacement,
            });
        }
    }
    Ok(())
}

/// Initialization is shell-free: a `shell` action, or a `set` value that runs
/// a command, is refused in either branch of every conditional, before
/// anything runs.
fn refuse_initialize_shells(nodes: &[LifecycleNode], source_file: &Path) -> Result<(), LifecycleError> {
    let mut offending: Option<&LifecycleAction> = None;
    for_each_action(nodes, &mut |action| {
        if offending.is_none() && runs_a_shell(action) {
            offending = Some(action);
        }
    });
    match offending {
        None => Ok(()),
        Some(action) => Err(LifecycleError::LifecycleActionPlacement {
            source_path: source_file.to_path_buf(),
            property: action.path.to_string(),
            action: "shell".to_string(),
            event: "initialize".to_string(),
        }),
    }
}

/// Every action, in both branches of every conditional, must be of a type
/// the host's registry declares for its event. Ignored actions have no type.
fn refuse_undeclared_action_types(
    nodes: &[LifecycleNode],
    signal: LifecycleSignal,
    source_file: &Path,
    registry: &EventRegistry,
) -> Result<(), LifecycleError> {
    let Some(id) = registry.id_of(signal) else {
        return Ok(());
    };
    let declared = registry.actions(id);
    let mut offending: Option<&LifecycleAction> = None;
    for_each_action(nodes, &mut |action| {
        if offending.is_none() && action_type(action).is_some_and(|kind| !declared.contains(kind)) {
            offending = Some(action);
        }
    });
    match offending {
        None => Ok(()),
        Some(action) => Err(LifecycleError::LifecycleActionPlacement {
            source_path: source_file.to_path_buf(),
            property: action.path.to_string(),
            action: action_verb(action).to_string(),
            event: registry.name(id).to_string(),
        }),
    }
}

/// The [`ActionType`] an action belongs to; an ignored action has none.
pub fn action_type(action: &LifecycleAction) -> Option<ActionType> {
    if runs_a_shell(action) {
        return Some(ActionType::Shell);
    }
    match &action.kind {
        LifecycleActionKind::LifecycleControl(_) => Some(ActionType::Flow),
        LifecycleActionKind::Communication(_) => Some(ActionType::Communicate),
        LifecycleActionKind::Shell(_) => Some(ActionType::Shell),
        LifecycleActionKind::SideEffect(_)
        | LifecycleActionKind::RuntimeSet(_)
        | LifecycleActionKind::ExpressionFunction(_)
        | LifecycleActionKind::Edit(_) => Some(ActionType::Expression),
        LifecycleActionKind::Ignored(_) => None,
    }
}

/// The verb an action was authored with.
fn action_verb(action: &LifecycleAction) -> &str {
    match &action.kind {
        LifecycleActionKind::LifecycleControl(control) => control.verb(),
        LifecycleActionKind::Communication(comm) => comm.channel.verb(),
        LifecycleActionKind::Shell(_) => "shell",
        LifecycleActionKind::SideEffect(effect) => &effect.verb,
        LifecycleActionKind::RuntimeSet(_) => "set",
        LifecycleActionKind::ExpressionFunction(func) => &func.function,
        LifecycleActionKind::Edit(_) => "edit",
        LifecycleActionKind::Ignored(ignored) => &ignored.verb,
    }
}

/// `signal`'s authored name under `registry`, falling back to the engine
/// slot's name for a slot the host does not expose.
pub(crate) fn event_name(registry: &EventRegistry, signal: LifecycleSignal) -> &str {
    registry.name_of(signal).unwrap_or(signal.property_name())
}

/// Parse a task's `setup:`/`teardown:` value into a typed stack rooted at
/// `property`.
///
/// `authored_value` is the authored counterpart of `raw` when `raw` was
/// completed by a schema first; `None` means `raw` is itself authored (see
/// [`LifecycleParseOptions::authored_values`]).
pub fn parse_task_action_stack_with(
    signal: LifecycleSignal,
    raw: &serde_json::Value,
    authored_value: Option<&serde_json::Value>,
    source_file: &Path,
    property: &str,
    authored: &AuthoredOrder,
    options: &LifecycleParseOptions<'_>,
) -> Result<Vec<LifecycleNode>, LifecycleError> {
    let parser = StackParser {
        signal,
        source_file,
        options,
    };
    // A stack's whole-value `set` `$( … )` is parsed like any other; sequence
    // preflight approves it, and an unapproved one refuses to run at its turn.
    parser.parse_stack(
        raw,
        &LifecyclePath::root(property),
        authored,
        AuthoredSource::from_option(authored_value),
    )
}

/// A `side_effect:` task's `set` stores data; it cannot run a command.
///
/// Sequence preflight approves the commands of a task's `setup:`/`teardown:`
/// stacks, not of its `side_effect:` action, so a whole-value `$( … )` there
/// would have no approved bytes. It is refused rather than stored as its own
/// text.
fn refuse_task_set_shell(action: &LifecycleAction, source_file: &Path) -> Result<(), LifecycleError> {
    let LifecycleActionKind::RuntimeSet(set) = &action.kind else {
        return Ok(());
    };
    match set.shell_values().next() {
        None => Ok(()),
        Some((key, _)) => Err(LifecycleError::LifecycleActionInvalidLongForm {
            source_path: source_file.to_path_buf(),
            property: action.path.parent().to_string(),
            action: "set".to_string(),
            message: format!(
                "`{key}` is a whole-value `$( … )`, and a `side_effect:` task's `set` cannot \
                 run a command; use a `shell:` task, or assign it with `set` in the task's \
                 `setup:`/`teardown:` or in the task document's own lifecycle"
            ),
            fault: ShapeFault::of(ShapeRule::SetShellInTask).name(key),
            source: None,
        }),
    }
}

/// Parse a task's `side_effect:` value: one action, written as a one-verb
/// dictionary in short or long form.
///
/// `property` is the source-rooted path of the value itself
/// (`tasks[0].side_effect`); the action is `{property}.{verb}`.
/// `authored_value` is the authored counterpart of `raw` when `raw` was
/// completed by a schema first; `None` means `raw` is itself authored (see
/// [`LifecycleParseOptions::authored_values`]).
pub fn parse_single_action_with(
    signal: LifecycleSignal,
    raw: &serde_json::Value,
    authored_value: Option<&serde_json::Value>,
    source_file: &Path,
    property: &str,
    authored_set_order: Option<&[String]>,
    options: &LifecycleParseOptions<'_>,
) -> Result<LifecycleAction, LifecycleError> {
    let path = LifecyclePath::root(property);
    let serde_json::Value::Object(map) = raw else {
        return Err(shape_error(
            source_file,
            &path,
            format!("`{property}` must be a one-verb dictionary, got {}", json_type_name(raw)),
            ShapeFault::of(ShapeRule::ActionType).actual_type(json_type_name(raw)),
        ));
    };
    let parser = StackParser {
        signal,
        source_file,
        options,
    };
    parser.reject_removed_keys(map, &path)?;
    let source = AuthoredSource::from_option(authored_value);
    let verbs = map.keys().filter(|key| key.as_str() != "no_error").count();
    if verbs != 1 {
        return Err(shape_error(
            source_file,
            &path,
            format!("`{property}` holds exactly one action, got {verbs} verbs"),
            ShapeFault::of(ShapeRule::ActionVerbCount).count(verbs),
        ));
    }
    // The caller holds a `set:` mapping's authored key order directly; every
    // other verb parses as a one-verb bundle.
    let action = match map.get("set") {
        // `set` takes no flag, so an authored one, even `null`, is refused; a
        // completed `false` is not authored.
        Some(_) if source.has_key(map, "no_error") => {
            return Err(shape_error(
                source_file,
                &path.field("no_error"),
                "`no_error` does not apply to `set`; a `set` failure always stops the stack"
                    .to_string(),
                ShapeFault::of(ShapeRule::SetFlag),
            ));
        }
        Some(value) => parse_runtime_set(value, source_file, &path.field("set"), authored_set_order)?,
        None => parser
            .parse_bundle(map, &path, &AuthoredOrder::default(), source)?
            .pop()
            .expect("one verb parses to one action"),
    };
    refuse_task_set_shell(&action, source_file)?;
    Ok(action)
}

/// Parses one stack's grammar for one event.
struct StackParser<'a> {
    signal: LifecycleSignal,
    source_file: &'a Path,
    options: &'a LifecycleParseOptions<'a>,
}

impl StackParser<'_> {
    /// A stack root: omitted/`null`, a list, a dictionary of verbs, or one
    /// call scalar. `[]` and `{}` are the empty stack.
    fn parse_stack(
        &self,
        value: &serde_json::Value,
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
    ) -> Result<Vec<LifecycleNode>, LifecycleError> {
        match value {
            serde_json::Value::Null => Ok(Vec::new()),
            serde_json::Value::Array(items) => self.parse_list(items, path, authored, source, 0),
            serde_json::Value::Object(map) => self.parse_dictionary(map, path, authored, source),
            // A whole root written as one call: `finalize: info('done')`.
            serde_json::Value::String(raw) => self.parse_call(raw, path).map(|action| vec![LifecycleNode::Action(action)]),
            other => Err(shape_error(
                self.source_file,
                path,
                format!(
                    "a lifecycle stack must be a list of actions, a dictionary of verbs, or one call, got {}",
                    json_type_name(other)
                ),
                ShapeFault::of(ShapeRule::StackType).actual_type(json_type_name(other)),
            )),
        }
    }

    /// The `loop:` block's lifecycle concerns: loose verb keys (a root
    /// dictionary) or a `gate:` stack, never both, and never `when`.
    ///
    /// Unlike an event, a gate is never `null` or `{}`: an explicit empty gate
    /// is `gate: []`.
    ///
    /// Removed keys are rejected before the iteration controls are filtered
    /// out, so an old `loop.stack` cannot disappear unnoticed. A `no_error`
    /// not authored (a completed default) is no concern at all.
    fn parse_loop_concerns(
        &self,
        loop_obj: &serde_json::Map<String, serde_json::Value>,
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
    ) -> Result<Vec<LifecycleNode>, LifecycleError> {
        // `action`/`actions` at the loop root are iteration controls, so only
        // the other removed keys are checked here, before filtering.
        let without_iteration: serde_json::Map<String, serde_json::Value> = loop_obj
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "action" | "actions"))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        self.reject_removed_keys(&without_iteration, path)?;
        if loop_obj.contains_key("when") {
            return Err(shape_error(
                self.source_file,
                &path.field("when"),
                "`when` cannot sit at the `loop:` root; put a guarded item in `gate:`".to_string(),
                ShapeFault::of(ShapeRule::LoopWhen),
            ));
        }
        let concerns = loop_concerns(loop_obj, source);
        if let Some(gate) = concerns.get("gate") {
            if let Some(loose) = concerns.keys().find(|key| key.as_str() != "gate") {
                return Err(shape_error(
                    self.source_file,
                    &path.field(loose.as_str()),
                    format!(
                        "`{path}.{loose}` cannot sit beside `{path}.gate`; a loop spells its lifecycle \
                         concerns as loose verb keys or as a `gate:` list, not both"
                    ),
                    ShapeFault::of(ShapeRule::LoopGateMixed).name(loose.as_str()),
                ));
            }
            let gate_path = path.field("gate");
            let empty_form = match gate {
                serde_json::Value::Null => Some(("`null`", "null")),
                serde_json::Value::Object(map) if map.is_empty() => Some(("an empty dictionary", "object")),
                _ => None,
            };
            if let Some((form, actual)) = empty_form {
                return Err(shape_error(
                    self.source_file,
                    &gate_path,
                    format!(
                        "`loop.gate` cannot be {form}; write `gate: []` for an explicit empty gate, \
                         or omit `gate`"
                    ),
                    ShapeFault::of(ShapeRule::LoopGateEmpty).actual_type(actual),
                ));
            }
            return self.parse_stack(gate, &gate_path, &authored.child("gate"), source.child("gate"));
        }
        if concerns.is_empty() {
            return Ok(Vec::new());
        }
        self.parse_bundle(&concerns, path, authored, source)
            .map(|actions| actions.into_iter().map(LifecycleNode::Action).collect())
    }

    /// A list: a stack root, or a `then`/`else` body. `depth` is the number
    /// of conditionals enclosing it.
    ///
    /// Within one list an unconditional directive that ends the event must be
    /// the last item; a guarded item never counts as unconditional, and `prep`
    /// returns, so items may follow it.
    fn parse_list(
        &self,
        items: &[serde_json::Value],
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
        depth: usize,
    ) -> Result<Vec<LifecycleNode>, LifecycleError> {
        let mut nodes = Vec::with_capacity(items.len());
        let mut terminal: Option<LifecyclePath> = None;
        for (index, item) in items.iter().enumerate() {
            if let Some(directive) = terminal.take() {
                return Err(LifecycleError::LifecycleActionOrder {
                    source_path: self.source_file.to_path_buf(),
                    property: directive.to_string(),
                });
            }
            for node in self.parse_item(item, &path.index(index), &authored.at(index), source.at(index), depth)? {
                if let LifecycleNode::Action(action) = &node
                    && action.ends_event()
                {
                    terminal = Some(action.path.clone());
                }
                nodes.push(node);
            }
        }
        Ok(nodes)
    }

    /// One list item: a bare zero-argument verb (`- stop`), a call
    /// (`- info('done')`), a dictionary bundle, or a `when` item.
    fn parse_item(
        &self,
        value: &serde_json::Value,
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
        depth: usize,
    ) -> Result<Vec<LifecycleNode>, LifecycleError> {
        let map = match value {
            serde_json::Value::String(raw) if is_bare_verb_text(raw) => {
                return self.parse_bare_verb(raw, path).map(|action| vec![LifecycleNode::Action(action)]);
            }
            serde_json::Value::String(raw) => {
                return self.parse_call(raw, path).map(|action| vec![LifecycleNode::Action(action)]);
            }
            serde_json::Value::Object(map) => map,
            other => {
                return Err(shape_error(
                    self.source_file,
                    path,
                    format!(
                        "a stack item must be a verb name or a dictionary, got {}",
                        json_type_name(other)
                    ),
                    ShapeFault::of(ShapeRule::ItemType).actual_type(json_type_name(other)),
                ));
            }
        };
        self.reject_removed_keys(map, path)?;
        if let Some(rule) = item_keys_rule(map, source) {
            return Err(rule.shape_error(self.source_file, path));
        }
        let Some(raw_when) = map.get("when") else {
            return Ok(self
                .parse_bundle(map, path, authored, source)?
                .into_iter()
                .map(LifecycleNode::Action)
                .collect());
        };

        let level = depth + 1;
        if level > MAX_CONDITIONAL_DEPTH {
            return Err(shape_error(
                self.source_file,
                &path.field("when"),
                format!(
                    "conditionals nest at most {MAX_CONDITIONAL_DEPTH} levels deep; this `when` is \
                     level {level}"
                ),
                ShapeFault::of(ShapeRule::ConditionalDepth).count(level).bounds(0, Some(MAX_CONDITIONAL_DEPTH)),
            ));
        }
        let when = self.parse_when(raw_when, &path.field("when"))?;

        let (then, otherwise) = if let Some(raw_then) = map.get("then") {
            if let Some(rule) = conditional_keys_rule(map, source) {
                return Err(rule.shape_error(self.source_file, path));
            }
            let then = self.parse_body(
                raw_then,
                &path.field("then"),
                &authored.child("then"),
                source.child("then"),
                level,
            )?;
            let otherwise = match map.get("else") {
                Some(raw_else) => self.parse_body(
                    raw_else,
                    &path.field("else"),
                    &authored.child("else"),
                    source.child("else"),
                    level,
                )?,
                None => Vec::new(),
            };
            (then, otherwise)
        } else {
            if let Some(rule) = guarded_keys_rule(map) {
                return Err(rule.shape_error(self.source_file, path));
            }
            let mut bundle = map.clone();
            bundle.remove("when");
            let then = self
                .parse_bundle(&bundle, path, authored, source)?
                .into_iter()
                .map(LifecycleNode::Action)
                .collect();
            (then, Vec::new())
        };

        Ok(vec![LifecycleNode::Conditional(LifecycleConditional {
            when,
            then,
            otherwise,
            path: path.clone(),
        })])
    }

    /// An explicitly authored `then:`/`else:` body: a non-empty list or a
    /// non-empty dictionary of verbs. `depth` is the enclosing conditional's
    /// level.
    fn parse_body(
        &self,
        value: &serde_json::Value,
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
        depth: usize,
    ) -> Result<Vec<LifecycleNode>, LifecycleError> {
        let branch = path.to_string();
        let branch = branch.rsplit('.').next().unwrap_or("then");
        match value {
            serde_json::Value::Array(items) if !items.is_empty() => {
                self.parse_list(items, path, authored, source, depth)
            }
            serde_json::Value::Object(map) if !source.is_empty(map) => {
                self.parse_dictionary(map, path, authored, source)
            }
            serde_json::Value::Null | serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                Err(shape_error(
                    self.source_file,
                    path,
                    format!("an explicit `{branch}` must contain at least one action"),
                    ShapeFault::of(ShapeRule::BranchEmpty).name(branch),
                ))
            }
            other => Err(shape_error(
                self.source_file,
                path,
                format!(
                    "`{branch}` must be a list of actions or a dictionary of verbs, got {}",
                    json_type_name(other)
                ),
                ShapeFault::of(ShapeRule::BranchType).name(branch).actual_type(json_type_name(other)),
            )),
        }
    }

    /// A dictionary of verbs standing for a whole stack or body. It expands
    /// in canonical order and never carries `when`.
    fn parse_dictionary(
        &self,
        map: &serde_json::Map<String, serde_json::Value>,
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
    ) -> Result<Vec<LifecycleNode>, LifecycleError> {
        self.reject_removed_keys(map, path)?;
        if let Some(rule) = dictionary_keys_rule(map) {
            return Err(rule.shape_error(self.source_file, path));
        }
        if source.is_empty(map) {
            return Ok(Vec::new());
        }
        Ok(self
            .parse_bundle(map, path, authored, source)?
            .into_iter()
            .map(LifecycleNode::Action)
            .collect())
    }

    /// Reject the removed spellings that can appear as keys: `stack`, the
    /// `action:` aggregator and discriminator, and `say_first`.
    fn reject_removed_keys(
        &self,
        map: &serde_json::Map<String, serde_json::Value>,
        path: &LifecyclePath,
    ) -> Result<(), LifecycleError> {
        let removed = if map.contains_key("stack") {
            Some((
                "stack",
                "write the event as an ordered list of actions, e.g. `start: [ { info: \"…\" } ]`"
                    .to_string(),
                RemovedRule::Stack,
                None,
            ))
        } else if map.contains_key("action") {
            let (replacement, rule, verb) = match map.get("action") {
                Some(serde_json::Value::String(verb)) if !map.contains_key("when") => (format!(
                    "write the verb as the key, e.g. `- {verb}: …`, with named parameters as \
                     `- {verb}: {{ … }}`"
                ), RemovedRule::ActionVerb, Some(verb.clone())),
                _ if map.contains_key("when") => (
                    "put the guarded actions under `then:` (or beside `when` as sibling verbs)"
                        .to_string(),
                    RemovedRule::ActionGuarded,
                    None,
                ),
                _ => ("list the actions directly, one verb per item, e.g. `- shell: \"…\"`"
                    .to_string(), RemovedRule::ActionList, None),
            };
            Some(("action", replacement, rule, verb))
        } else if map.contains_key("say_first") {
            Some((
                "say_first",
                "use `say`, and order the list: items run in the order written".to_string(),
                RemovedRule::SayFirst,
                None,
            ))
        } else {
            None
        };
        match removed {
            None => Ok(()),
            Some((key, replacement, rule, action)) => Err(LifecycleError::RemovedGrammar {
                source_path: self.source_file.to_path_buf(),
                path: path.field(key).to_string(),
                removed: key.to_string(),
                replacement,
                rule,
                action,
            }),
        }
    }

    fn parse_when(&self, value: &serde_json::Value, path: &LifecyclePath) -> Result<Expr, LifecycleError> {
        // `when` is always an expression judged by truthiness, never routed through the
        // literal-default action-value rule.
        match value {
            serde_json::Value::String(text) => parse(text).map_err(|source| {
                LifecycleError::LifecycleWhenExpressionInvalid {
                    source_path: self.source_file.to_path_buf(),
                    property: path.to_string(),
                    message: format!("`when` is not a valid expression: {source}"),
                    source,
                }
            }),
            other => Err(shape_error(
                self.source_file,
                path,
                format!("`when` must be a string, got {}", json_type_name(other)),
                ShapeFault::of(ShapeRule::WhenType).actual_type(json_type_name(other)),
            )),
        }
    }

    /// A bare verb name as a list item: a zero-argument action such as
    /// `- stop`, or empty text ([`bare_verb_action`]), placed in this event.
    fn parse_bare_verb(&self, raw: &str, item: &LifecyclePath) -> Result<LifecycleAction, LifecycleError> {
        let ignores = |verb: &str| self.options.unknown_verbs.ignores(verb);
        let action = bare_verb_action(raw, item, self.signal, self.source_file, &ignores)?;
        self.check_placement(&action)?;
        Ok(action)
    }

    /// One action written as a call scalar, at the scalar's own `path`
    /// ([`call_action`]), meeting the same placement and effect checks as a
    /// mapping.
    fn parse_call(&self, raw: &str, path: &LifecyclePath) -> Result<LifecycleAction, LifecycleError> {
        let ignores = |verb: &str| self.options.unknown_verbs.ignores(verb);
        let event = event_name(self.options.registry, self.signal);
        let action = call_action(raw, path, self.signal, event, self.source_file, &ignores)?;
        self.check_placement(&action)?;
        self.check_effect(&action)?;
        Ok(action)
    }

    /// Expand a dictionary bundle into its actions, in canonical order:
    /// `set`; the communication verbs; `shell`; side-effect and
    /// expression-function verbs by ascending ASCII name; the one directive.
    /// A bundle holds at most one directive, and the returning `prep` counts
    /// as one, so it too runs after the bundle's other verbs.
    ///
    /// `map` holds verbs plus an optional sibling `no_error`; a caller has
    /// already removed `when`. Several verbs use short form only; one verb may
    /// use long form.
    ///
    /// A `no_error` counts only where `source` shows it authored and
    /// non-null ([`LifecycleParseOptions::authored_values`]); its value is
    /// read through [`literal_flag`]. A flag written both beside a long form
    /// and inside it is refused, even when the two agree.
    fn parse_bundle(
        &self,
        map: &serde_json::Map<String, serde_json::Value>,
        path: &LifecyclePath,
        authored: &AuthoredOrder,
        source: AuthoredSource<'_>,
    ) -> Result<Vec<LifecycleAction>, LifecycleError> {
        let sibling_no_error = sibling_flag(map, source).map_err(|rule| rule.shape_error(self.source_file, path))?;
        let verbs: Vec<(&String, &serde_json::Value)> =
            map.iter().filter(|(key, _)| key.as_str() != "no_error").collect();
        if let Some(rule) = empty_bundle_rule(&verbs) {
            return Err(rule.shape_error(self.source_file, path));
        }
        let ignores = |verb: &str| self.options.unknown_verbs.ignores(verb);
        for (verb, _) in &verbs {
            if verb.as_str() != "set" && !is_known_lifecycle_verb(verb) && !ignores(verb) {
                return Err(unknown_verb(self.source_file, &path.field(verb.as_str()).to_string(), verb));
            }
        }
        if map.contains_key("say") && map.contains_key("speak") && !ignores("say") {
            return Err(LifecycleError::LifecycleSayConflict(path.to_string()));
        }
        if let Some(rule) = set_flag_rule(map, source, &verbs) {
            return Err(rule.shape_error(self.source_file, path));
        }
        if verbs.iter().filter(|(verb, _)| is_lifecycle_control_verb(verb) && !ignores(verb)).count() > 1 {
            return Err(LifecycleError::LifecycleMultipleLifecycleActions {
                source_path: self.source_file.to_path_buf(),
                property: path.to_string(),
            });
        }

        let several = verbs.len() > 1;
        let mut ranked = Vec::with_capacity(verbs.len());
        for (verb, value) in verbs {
            let verb_path = path.field(verb.as_str());
            let mut action = if ignores(verb) {
                // The operand is never read, so its shape cannot fail the
                // bundle.
                ignored_action(verb, verb_path)
            } else if verb == "set" {
                self.parse_runtime_set(value, &verb_path, authored.child("set").key_order())?
            } else if let serde_json::Value::Object(params) = value {
                if several {
                    return Err(shape_error(
                        self.source_file,
                        &verb_path,
                        format!(
                            "`{verb}` uses long form, which a dictionary allows only when it holds \
                             one verb; use a list when several actions need named parameters"
                        ),
                        ShapeFault::of(ShapeRule::LongFormAmongSeveral).name(verb.as_str()),
                    ));
                }
                let (action, inner_no_error) =
                    self.parse_long_form(verb, params, &verb_path, source.child(verb.as_str()))?;
                if let Some(rule) = duplicate_flag_rule(verb, inner_no_error, sibling_no_error.is_some()) {
                    return Err(rule.shape_error(self.source_file, path));
                }
                action
            } else {
                let property = verb_path.to_string();
                let kind = parse_short_form(self.signal, verb, value, self.source_file, &property)?;
                LifecycleAction {
                    kind,
                    no_error: false,
                    path: verb_path,
                    call: None,
                }
            };
            if let Some(flag) = sibling_no_error
                && verb != "set"
            {
                action.no_error = flag;
            }
            self.check_placement(&action)?;
            self.check_effect(&action)?;
            ranked.push((canonical_rank(verb), action));
        }
        ranked.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(ranked.into_iter().map(|(_, action)| action).collect())
    }

    /// A one-verb long form: `verb: { <params>, no_error? }`. Returns the
    /// action and whether `source` shows the map's own `no_error` authored
    /// (non-null); an unauthored one is a completed default and is skipped.
    fn parse_long_form(
        &self,
        verb: &str,
        map: &serde_json::Map<String, serde_json::Value>,
        path: &LifecyclePath,
        source: AuthoredSource<'_>,
    ) -> Result<(LifecycleAction, bool), LifecycleError> {
        let property = path.to_string();
        let communication = CommunicationChannel::from_verb(verb).is_some();
        let mut no_error: Option<bool> = None;
        let mut with: Option<WithOverlay> = None;
        let mut params: Vec<(String, Expr)> = Vec::new();
        for (key, value) in map {
            if key == "no_error" {
                if source.written(map, "no_error").is_some() {
                    no_error = literal_flag("no_error", value).map_err(|(message, fault)| {
                        LifecycleError::LifecycleActionInvalidLongForm {
                            source_path: self.source_file.to_path_buf(),
                            property: property.clone(),
                            action: verb.to_string(),
                            message,
                            fault,
                            source: None,
                        }
                    })?;
                }
                continue;
            }
            if communication && matches!(key.as_str(), "message" | "sound" | "route") {
                let replacement = if key == "route" {
                    "remove `route`; it was never read, and messaging routes come from Claudine's \
                     configuration"
                        .to_string()
                } else {
                    format!("name the payload `text`: `{verb}: {{ text: … }}`")
                };
                return Err(LifecycleError::RemovedGrammar {
                    source_path: self.source_file.to_path_buf(),
                    path: path.field(key.as_str()).to_string(),
                    removed: format!("{verb}.{key}"),
                    replacement,
                    rule: if key == "route" { RemovedRule::Route } else { RemovedRule::Payload },
                    action: Some(verb.to_string()),
                });
            }
            // `with` is the one mapping-valued action parameter, and only the
            // directives that read a document take it.
            if key == "with" {
                if !matches!(verb, "proxy" | "retry" | "prep") {
                    return Err(LifecycleError::LifecycleWithUnsupported {
                        source_path: self.source_file.to_path_buf(),
                        property,
                        verb: verb.to_string(),
                    });
                }
                with = Some(parse_with(value, self.source_file, path, verb)?);
                continue;
            }
            // `break.code` is a literal exit code: a quoted or interpolated
            // number would pass the expression rule below.
            if verb == "break" && key == "code" && !value.is_number() {
                return Err(LifecycleError::LifecycleInvalidArgs {
                    source_path: self.source_file.to_path_buf(),
                    property,
                    action: verb.to_string(),
                    message: format!(
                        "`break.code` must be an integer from 0 to 255, got {}",
                        json_type_name(value)
                    ),
                    fault: ShapeFault::of(ShapeRule::BreakCode).actual_type(json_type_name(value)),
                });
            }
            // `edit`'s flags are literals, converted as the schema converts
            // them; a `null` flag is no value, never `false` by accident.
            if verb == "edit" && matches!(key.as_str(), "create_new" | "gui") {
                let flag = literal_flag(&format!("edit.{key}"), value).map_err(|(message, fault)| {
                    LifecycleError::LifecycleInvalidArgs {
                        source_path: self.source_file.to_path_buf(),
                        property: path.field(key.as_str()).to_string(),
                        action: verb.to_string(),
                        message,
                        fault,
                    }
                })?;
                if let Some(flag) = flag {
                    params.push((key.clone(), Expr::BoolLiteral(flag)));
                }
                continue;
            }
            // An `edit` target is text: `file: 5` names the file `5`. A
            // recovery `delay` or `backoff` is judged as written, since a
            // completing schema may already have turned `delay: 5` into text.
            let value = if verb == "edit" && key == "file" {
                edit_file_value(value)
            } else if matches!(verb, "retry" | "resume") && matches!(key.as_str(), "delay" | "backoff") {
                std::borrow::Cow::Borrowed(source.as_written(map, key).unwrap_or(value))
            } else {
                std::borrow::Cow::Borrowed(value)
            };
            let value = value.as_ref();
            // Direct YAML object literals are not parameter values; object
            // data must be passed through a whole-value `{{ ... }}` span.
            if let serde_json::Value::Object(_) = value {
                return Err(LifecycleError::LifecycleObjectDataThroughInterpolationParameter {
                    source_path: self.source_file.to_path_buf(),
                    property,
                    verb: verb.to_string(),
                    param: key.clone(),
                });
            }
            let expr = action_value_to_expr(value).map_err(|source| {
                LifecycleError::LifecycleActionInvalidLongForm {
                    source_path: self.source_file.to_path_buf(),
                    property: property.clone(),
                    action: verb.to_string(),
                    message: format!("`{property}.{key}` is not a valid value: {source}"),
                    fault: ShapeFault::of(ShapeRule::InvalidValue).name(format!("{property}.{key}")),
                    source: Some(source),
                }
            })?;
            params.push((key.clone(), expr));
        }
        let kind = build_action_from_params(self.signal, verb, params, with, self.source_file, &property)?;
        Ok((
            LifecycleAction {
                kind,
                no_error: no_error.unwrap_or(false),
                path: path.clone(),
                call: None,
            },
            source.written(map, "no_error").is_some(),
        ))
    }

    /// Parse the only authored `set` form: a literal destination map.
    /// `path` is the `set` verb's own path.
    fn parse_runtime_set(
        &self,
        value: &serde_json::Value,
        path: &LifecyclePath,
        authored_order: Option<&[String]>,
    ) -> Result<LifecycleAction, LifecycleError> {
        parse_runtime_set(value, self.source_file, path, authored_order)
    }

    /// Cancellation permits only `stop`; `skip` belongs to initialization.
    fn check_placement(&self, action: &LifecycleAction) -> Result<(), LifecycleError> {
        if let LifecycleActionKind::LifecycleControl(control) = &action.kind
            && !control.is_valid_for(self.signal)
        {
            return Err(LifecycleError::LifecycleActionPlacement {
                source_path: self.source_file.to_path_buf(),
                property: action.path.to_string(),
                action: control.verb().to_string(),
                event: event_name(self.options.registry, self.signal).to_string(),
            });
        }
        Ok(())
    }

    /// A literal `effect` name must be in the caller's catalog. A
    /// `{{ … }}` name is checked when the event resolves it.
    fn check_effect(&self, action: &LifecycleAction) -> Result<(), LifecycleError> {
        if let LifecycleActionKind::Communication(comm) = &action.kind
            && comm.channel == CommunicationChannel::Effect
            && let Expr::StringLiteral(name) = &comm.text
            && !name.contains("{{")
            && !(self.options.is_known_effect)(name)
        {
            return Err(LifecycleError::LifecycleUnknownEffect(
                action.path.to_string(),
                name.clone(),
            ));
        }
        Ok(())
    }
}

/// Where a verb falls in a bundle's canonical order.
fn canonical_rank(verb: &str) -> (u8, u8, String) {
    const COMMUNICATION: &[&str] = &[
        "stdout", "stderr", "info", "warn", "success", "message", "notify", "effect", "say",
    ];
    let communication_verb = if verb == "speak" { "say" } else { verb };
    if verb == "set" {
        (0, 0, String::new())
    } else if let Some(position) = COMMUNICATION.iter().position(|c| *c == communication_verb) {
        (1, position as u8, String::new())
    } else if verb == "shell" {
        (2, 0, String::new())
    } else if is_lifecycle_control_verb(verb) {
        (4, 0, String::new())
    } else {
        (3, 0, verb.to_string())
    }
}

/// A placement or branch-shape rule an authored action dictionary breaks:
/// the message, and the keys leading from the dictionary to the offending
/// value (none for the dictionary itself).
///
/// The parser and passive schema validation ([`placement_rule`]) read these
/// rules from the same functions, so the two cannot disagree on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlacementRule {
    pub(crate) at: Vec<String>,
    pub(crate) message: String,
    /// Whether the value has the wrong type rather than the wrong place.
    pub(crate) mistyped: bool,
    pub(crate) fault: ShapeFault,
}

impl PlacementRule {
    fn new(at: &[&str], message: impl Into<String>, fault: ShapeFault) -> Self {
        Self {
            at: at.iter().map(|key| (*key).to_string()).collect(),
            message: message.into(),
            mistyped: false,
            fault,
        }
    }

    fn shape_error(self, source_file: &Path, path: &LifecyclePath) -> LifecycleError {
        let path = self.at.iter().fold(path.clone(), |path, key| path.field(key));
        shape_error(source_file, &path, self.message, self.fault)
    }
}

/// Where an action dictionary sits in a lifecycle stack, which decides the
/// rules [`placement_rule`] applies to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionMapPosition {
    /// A list item: a bundle, a single action, or a `when` item.
    Item,
    /// A stack root or a `then`/`else` body written as a dictionary.
    Dictionary,
    /// A `loop:` block, whose loose verbs sit beside its iteration controls.
    Loop,
}

/// The first placement or branch-shape rule the authored dictionary `map`
/// breaks at `position`, in the order the parser checks them, without
/// parsing any verb: an empty item, `then`/`else` without `when`, a flag or
/// sibling beside `then`, `else` without `then`, a `when` with nothing to
/// guard, `when`/`then`/`else` in a dictionary of verbs, a flag that is not
/// a literal boolean (beside the verbs or inside a single long form), a flag
/// with no action, a flag on `set`, and a flag written both beside a long
/// form and inside it.
///
/// `authored` is `map`'s authored counterpart ([`AuthoredSource`]): only a
/// flag it shows written counts as a placement. `provided` says whether the
/// host parses `verb`'s long form at all; a verb it ignores keeps its value
/// unread, so its inner flag breaks no rule.
pub(crate) fn placement_rule(
    map: &serde_json::Map<String, serde_json::Value>,
    position: ActionMapPosition,
    authored: AuthoredSource<'_>,
    provided: &dyn Fn(&str) -> bool,
) -> Option<PlacementRule> {
    let concerns;
    let bundle = match position {
        ActionMapPosition::Dictionary => {
            if let Some(rule) = dictionary_keys_rule(map) {
                return Some(rule);
            }
            if authored.is_empty(map) {
                return None;
            }
            map
        }
        ActionMapPosition::Item => {
            if let Some(rule) = item_keys_rule(map, authored) {
                return Some(rule);
            }
            if !map.contains_key("when") {
                map
            } else if map.contains_key("then") {
                return conditional_keys_rule(map, authored);
            } else {
                if let Some(rule) = guarded_keys_rule(map) {
                    return Some(rule);
                }
                concerns = map.iter().filter(|(key, _)| key.as_str() != "when").map(|(key, value)| (key.clone(), value.clone())).collect();
                &concerns
            }
        }
        ActionMapPosition::Loop => {
            if map.contains_key("when") || map.contains_key("gate") {
                return None;
            }
            concerns = loop_concerns(map, authored);
            if concerns.is_empty() {
                return None;
            }
            &concerns
        }
    };
    let sibling = match sibling_flag(bundle, authored) {
        Ok(sibling) => sibling,
        Err(mut rule) => {
            rule.mistyped = true;
            return Some(rule);
        }
    };
    let verbs: Vec<(&String, &serde_json::Value)> = bundle.iter().filter(|(key, _)| key.as_str() != "no_error").collect();
    if let Some(rule) = empty_bundle_rule(&verbs).or_else(|| set_flag_rule(bundle, authored, &verbs)) {
        return Some(rule);
    }
    let [(verb, serde_json::Value::Object(params))] = verbs.as_slice() else {
        return None;
    };
    if verb.as_str() == "set" || !provided(verb) {
        return None;
    }
    let inner = authored.child(verb);
    let value = inner.written(params, "no_error")?;
    if let Err((message, fault)) = literal_flag("no_error", value) {
        return Some(PlacementRule {
            at: vec![(*verb).clone(), "no_error".to_string()],
            message,
            mistyped: true,
            fault,
        });
    }
    duplicate_flag_rule(verb, true, sibling.is_some())
}

/// A list item's keys before anything in it is parsed: it holds something
/// authored, and `then`/`else` sit only beside `when`.
fn item_keys_rule(map: &serde_json::Map<String, serde_json::Value>, source: AuthoredSource<'_>) -> Option<PlacementRule> {
    if source.is_empty(map) {
        return Some(PlacementRule::new(&[], "a stack item cannot be empty", ShapeFault::of(ShapeRule::ItemEmpty)));
    }
    if map.contains_key("when") {
        return None;
    }
    ["then", "else"]
        .into_iter()
        .find(|key| map.contains_key(*key))
        .map(|key| PlacementRule::new(&[key], format!("`{key}` requires `when` on the same item"), ShapeFault::of(ShapeRule::BranchWithoutWhen).name(key)))
}

/// A `when` item with `then`: no authored flag and no other sibling beside
/// the branches. An unauthored `no_error` (a completed default) is not a
/// sibling.
fn conditional_keys_rule(map: &serde_json::Map<String, serde_json::Value>, source: AuthoredSource<'_>) -> Option<PlacementRule> {
    if source.written(map, "no_error").is_some() {
        return Some(PlacementRule::new(
            &["no_error"],
            "`no_error` cannot sit beside `then`/`else`; put it on the actions in the body",
            ShapeFault::of(ShapeRule::FlagBesideBranches),
        ));
    }
    map.keys()
        .find(|key| !matches!(key.as_str(), "when" | "then" | "else" | "no_error"))
        .map(|extra| {
            PlacementRule::new(
                &[extra.as_str()],
                format!("a `when` item with `then` cannot also carry the sibling `{extra}`; move it into `then`"),
                ShapeFault::of(ShapeRule::SiblingBesideThen).name(extra.as_str()),
            )
        })
}

/// A `when` item without `then`: no `else`, and at least one action beside
/// `when` (a flag alone guards nothing).
fn guarded_keys_rule(map: &serde_json::Map<String, serde_json::Value>) -> Option<PlacementRule> {
    if map.contains_key("else") {
        return Some(PlacementRule::new(&["else"], "`else` requires `then`; write the true branch under `then`", ShapeFault::of(ShapeRule::ElseWithoutThen)));
    }
    map.keys()
        .all(|key| matches!(key.as_str(), "when" | "no_error"))
        .then(|| PlacementRule::new(&[], "a `when` item needs `then` or sibling actions", ShapeFault::of(ShapeRule::WhenWithoutAction)))
}

/// A dictionary of verbs standing for a stack or body never carries
/// `when`, `then`, or `else`.
fn dictionary_keys_rule(map: &serde_json::Map<String, serde_json::Value>) -> Option<PlacementRule> {
    ["when", "then", "else"].into_iter().find(|key| map.contains_key(*key)).map(|key| {
        PlacementRule::new(
            &[key],
            format!("a dictionary of verbs never carries `{key}`; write a guarded list item (`- when: …`) instead"),
            ShapeFault::of(ShapeRule::DictionaryBranchKey).name(key),
        )
    })
}

/// The authored `no_error` beside a bundle's verbs, read as a literal flag.
fn sibling_flag(map: &serde_json::Map<String, serde_json::Value>, source: AuthoredSource<'_>) -> Result<Option<bool>, PlacementRule> {
    match source.written(map, "no_error") {
        None => Ok(None),
        Some(value) => literal_flag("no_error", value).map_err(|(message, fault)| PlacementRule::new(&["no_error"], message, fault)),
    }
}

/// A flag needs an action beside it.
fn empty_bundle_rule(verbs: &[(&String, &serde_json::Value)]) -> Option<PlacementRule> {
    verbs.is_empty().then(|| PlacementRule::new(&[], "`no_error` needs an action beside it", ShapeFault::of(ShapeRule::FlagWithoutAction)))
}

/// `set` takes no flag: an authored one, even `null`, is refused; a
/// completed `false` is not authored.
fn set_flag_rule(
    map: &serde_json::Map<String, serde_json::Value>,
    source: AuthoredSource<'_>,
    verbs: &[(&String, &serde_json::Value)],
) -> Option<PlacementRule> {
    (source.has_key(map, "no_error") && verbs.len() == 1 && verbs[0].0 == "set").then(|| {
        PlacementRule::new(
            &["no_error"],
            "`no_error` does not apply to `set`; a `set` failure always stops the stack",
            ShapeFault::of(ShapeRule::SetFlag),
        )
    })
}

/// A flag written both beside a long form and inside it is refused, even
/// when the two agree.
fn duplicate_flag_rule(verb: &str, inner: bool, sibling: bool) -> Option<PlacementRule> {
    (inner && sibling).then(|| {
        PlacementRule::new(
            &[verb, "no_error"],
            format!("`no_error` is set both beside `{verb}` and inside it; keep one"),
            ShapeFault::of(ShapeRule::DuplicateFlag).name(verb),
        )
    })
}

/// A `loop:` block's lifecycle concerns: every key but the iteration
/// controls, and its `no_error` only where it is authored.
fn loop_concerns(
    loop_obj: &serde_json::Map<String, serde_json::Value>,
    source: AuthoredSource<'_>,
) -> serde_json::Map<String, serde_json::Value> {
    let authored_no_error = source.written(loop_obj, "no_error").is_some();
    loop_obj
        .iter()
        .filter(|(key, _)| !LOOP_ITERATION_KEYS.contains(&key.as_str()))
        .filter(|(key, _)| authored_no_error || key.as_str() != "no_error")
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn shape_error(source_file: &Path, path: &LifecyclePath, message: String, fault: ShapeFault) -> LifecycleError {
    LifecycleError::LifecycleStackInvalidShape {
        source_path: source_file.to_path_buf(),
        property: path.to_string(),
        message,
        fault,
    }
}

fn unknown_verb(source_file: &Path, property: &str, verb: &str) -> LifecycleError {
    let rewrite = did_you_mean_verb(verb)
        .map(|suggestion| format!("; did you mean `{suggestion}`?"))
        .unwrap_or_default();
    LifecycleError::LifecycleUnknownVerb {
        source_path: source_file.to_path_buf(),
        property: property.to_string(),
        verb: verb.to_string(),
        rewrite,
    }
}

/// The opaque action an unknown verb becomes under
/// [`UnknownVerbPolicy::Ignore`].
fn ignored_action(verb: &str, path: LifecyclePath) -> LifecycleAction {
    LifecycleAction {
        kind: LifecycleActionKind::Ignored(IgnoredAction {
            verb: verb.to_string(),
            path: path.clone(),
        }),
        no_error: false,
        path,
        call: None,
    }
}

/// Whether a list item's text is empty or one bare identifier (`stop`,
/// `set-frontmatter`), by the expression lexer's identifier rule. Any other
/// text is a call, or an expression the call grammar refuses.
fn is_bare_verb_text(raw: &str) -> bool {
    if raw.trim().is_empty() {
        return true;
    }
    match lex_spanned(raw).as_deref() {
        Ok([name, end]) => matches!((&name.value, &end.value), (Token::Variable(name), Token::Eof) if !name.contains('.')),
        _ => false,
    }
}

/// A scalar recognized as one call, before its name is bound to a verb. Every
/// span is a byte range into the scalar.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub struct CallScalar {
    /// The outer name.
    pub verb: String,
    /// The whole call, from the name to the closing parenthesis.
    pub span: std::ops::Range<usize>,
    #[allow(missing_docs)]
    pub name_span: std::ops::Range<usize>,
    /// The byte offset of the closing parenthesis.
    pub close: usize,
    /// The operands, in authored order.
    pub operands: Vec<SpannedExpr>,
}

/// Why a scalar is not one call.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub enum CallScalarError {
    /// The scalar is not an expression; `span` is the offending token, or the
    /// insertion point at the end.
    Malformed {
        #[allow(missing_docs)]
        error: crate::markdown::compose::expression::ParseError,
        #[allow(missing_docs)]
        span: std::ops::Range<usize>,
    },
    /// The scalar is an expression but not one unwrapped call. `span` is the
    /// callback operand a call cannot take; `None` anchors the whole scalar.
    Shape {
        #[allow(missing_docs)]
        span: Option<std::ops::Range<usize>>,
    },
}

/// Recognize `raw` as one call: an identifier, then `(`, whose matching `)`
/// ends the scalar (surrounding whitespace aside). The lifecycle parser, its
/// preflight, and the editor share this recognizer.
///
/// The token check is needed beside the tree: the parser lowers `a && b`
/// into a call of `and`, and `info('x').text` or `(info('x'))` wrap one.
/// An operand is an ordinary expression, so a nested call or callback inside
/// it is the expression's own; a callback written as a whole operand is not
/// a value, and the call is refused at it.
#[doc(hidden)]
pub fn parse_call_scalar(raw: &str) -> Result<CallScalar, CallScalarError> {
    let tokens = lex_spanned(raw);
    let expr = parse_spanned(raw).map_err(|error| {
        let at = error.position;
        let span = tokens
            .as_ref()
            .ok()
            .and_then(|tokens| tokens.iter().find(|token| token.span.start == at && !token.span.is_empty()))
            .map_or(at..at, |token| token.span.clone());
        CallScalarError::Malformed { error, span }
    })?;
    let tokens = tokens.expect("an expression that parses lexes");
    let shape = || CallScalarError::Shape { span: None };
    let [name, open, ..] = tokens.as_slice() else {
        return Err(shape());
    };
    let (Token::Variable(verb), Token::LParen) = (&name.value, &open.value) else {
        return Err(shape());
    };
    let mut depth = 0usize;
    let close = tokens
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, token)| match token.value {
            Token::LParen => {
                depth += 1;
                false
            }
            Token::RParen => {
                depth -= 1;
                depth == 0
            }
            _ => false,
        })
        .map(|(index, _)| index)
        .ok_or_else(shape)?;
    if !matches!(tokens.get(close + 1).map(|token| &token.value), Some(Token::Eof)) {
        return Err(shape());
    }
    let operands = match expr.kind {
        SpannedExprKind::FunctionCall { args, .. } => args,
        SpannedExprKind::CallbackCall { args, .. } => {
            let callback = args.iter().find(|arg| matches!(arg, SpannedCallArgument::Callback(_)));
            return Err(CallScalarError::Shape { span: callback.map(SpannedCallArgument::span) });
        }
        _ => return Err(shape()),
    };
    Ok(CallScalar {
        verb: verb.clone(),
        span: name.span.start..tokens[close].span.end,
        name_span: name.span.clone(),
        close: tokens[close].span.start,
        operands,
    })
}

/// One string a stack slot holds, as the lifecycle parser admits it before
/// the event's placement and effect checks: a list item (`item`) of bare text
/// is a zero-argument verb ([`bare_verb_action`]), and any other string is
/// one call ([`call_action`]). `ignores` is the profile's unknown-verb policy
/// ([`UnknownVerbPolicy::ignores`]); `event` names the event in a call
/// failure. Schema validation runs this on every string its stack types
/// admit, so a string match never stands for an accepted action, and the
/// editor runs it on every stack scalar it reports, so its verdict is the
/// parser's own.
#[doc(hidden)]
pub fn scalar_action(
    raw: &str,
    item: bool,
    path: &LifecyclePath,
    signal: LifecycleSignal,
    event: &str,
    source_file: &Path,
    ignores: &dyn Fn(&str) -> bool,
) -> Result<LifecycleAction, LifecycleError> {
    if item && is_bare_verb_text(raw) {
        bare_verb_action(raw, path, signal, source_file, ignores)
    } else {
        call_action(raw, path, signal, event, source_file, ignores)
    }
}

/// A bare verb name as a list item (`- stop`) at `item`: a zero-argument
/// action, or an [`IgnoredAction`] where `ignores` says so. Empty text and a
/// bare `set` are refused.
fn bare_verb_action(
    raw: &str,
    item: &LifecyclePath,
    signal: LifecycleSignal,
    source_file: &Path,
    ignores: &dyn Fn(&str) -> bool,
) -> Result<LifecycleAction, LifecycleError> {
    let verb = raw.trim();
    let property = item.to_string();
    if verb.is_empty() {
        return Err(LifecycleError::LifecycleActionInvalidShortForm {
            source_path: source_file.to_path_buf(),
            property,
            raw: raw.to_string(),
            message: "action cannot be empty".to_string(),
        });
    }
    if verb == "set" {
        return Err(LifecycleError::LifecycleSetNotMapping {
            source_path: source_file.to_path_buf(),
            property,
            path: "set".to_string(),
            actual: "bare name".to_string(),
        });
    }
    let path = item.field(verb);
    let property = path.to_string();
    if ignores(verb) {
        return Ok(ignored_action(verb, path));
    }
    if !is_known_lifecycle_verb(verb) {
        return Err(unknown_verb(source_file, &property, verb));
    }
    let kind = validate_positional_arity_and_build(signal, verb, Vec::new(), source_file, &property)?;
    Ok(LifecycleAction {
        kind,
        no_error: false,
        path,
        call: None,
    })
}

/// One action written as a call scalar, at the scalar's own `path`.
///
/// Once the outer name and call shape are recognized, a verb `ignores`
/// names becomes an [`IgnoredAction`] with its operands unread, and an
/// unknown one is refused; otherwise the operands bind to the verb's
/// positions ([`build_call_action`]).
fn call_action(
    raw: &str,
    path: &LifecyclePath,
    signal: LifecycleSignal,
    event: &str,
    source_file: &Path,
    ignores: &dyn Fn(&str) -> bool,
) -> Result<LifecycleAction, LifecycleError> {
    let property = path.to_string();
    let fail = |kind: LifecycleCallFailureKind, span: Option<std::ops::Range<usize>>| {
        LifecycleError::Call(Box::new(LifecycleCallFailure {
            source_path: source_file.to_path_buf(),
            property: property.clone(),
            event: event.to_string(),
            authored: raw.to_string(),
            kind,
            span,
        }))
    };
    let scalar = parse_call_scalar(raw).map_err(|error| match error {
        CallScalarError::Malformed { error, span } => fail(LifecycleCallFailureKind::Malformed(error), Some(span)),
        CallScalarError::Shape { span } => fail(LifecycleCallFailureKind::Shape, span),
    })?;
    let verb = scalar.verb.as_str();
    if ignores(verb) {
        return Ok(ignored_action(verb, path.clone()));
    }
    if !is_known_lifecycle_verb(verb) {
        return Err(unknown_verb(source_file, &property, verb));
    }
    let call = LifecycleCall {
        verb: scalar.verb,
        authored: raw.to_string(),
        span: scalar.span,
        name_span: scalar.name_span,
        close: scalar.close,
        operands: scalar.operands,
    };
    let kind = build_call_action(signal, &call, source_file, &property, &fail)?;
    Ok(LifecycleAction {
        kind,
        no_error: false,
        path: path.clone(),
        call: Some(Box::new(call)),
    })
}

/// Parse the only authored lifecycle `set` form: a literal destination map.
///
/// `path` is the `set` verb's own path; diagnostics name it as
/// `{parent}` plus a `set`-rooted suffix.
fn parse_runtime_set(
    value: &serde_json::Value,
    source_file: &Path,
    path: &LifecyclePath,
    authored_order: Option<&[String]>,
) -> Result<LifecycleAction, LifecycleError> {
    let owner = path.parent().to_string();
    let Some(map) = value.as_object() else {
        let actual = match value {
            serde_json::Value::Array(_) => {
                return Err(LifecycleError::LifecycleSetPositionalRemoved {
                    source_path: source_file.to_path_buf(),
                    property: owner,
                    path: "set".to_string(),
                });
            }
            serde_json::Value::String(raw) => {
                let trimmed = raw.trim();
                let spans = ExpressionFinder::find_all_plain(trimmed);
                if let Some(span) = spans.first()
                    && spans.len() == 1
                    && span.start == 0
                    && span.end == trimmed.len()
                {
                    "whole-mapping interpolation"
                } else {
                    json_type_name(value)
                }
            }
            _ => json_type_name(value),
        };
        return Err(LifecycleError::LifecycleSetNotMapping {
            source_path: source_file.to_path_buf(),
            property: owner,
            path: "set".to_string(),
            actual: actual.to_string(),
        });
    };

    let authored: IndexMap<String, serde_json::Value> = map
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let set = RuntimeSet::new_with_order(authored, authored_order).map_err(|error| match error {
        RuntimeSetError::EmptyKey => LifecycleError::LifecycleSetInvalidKey {
            source_path: source_file.to_path_buf(),
            property: owner.clone(),
            path: "set".to_string(),
            key: String::new(),
            message: "destination keys must not be empty".to_string(),
        },
        RuntimeSetError::DynamicKey(key) => LifecycleError::LifecycleSetInvalidKey {
            source_path: source_file.to_path_buf(),
            property: owner.clone(),
            path: if is_safe_path_segment(&key) {
                format!("set.{key}")
            } else {
                "set".to_string()
            },
            key,
            message: "destination keys must be literal and are never interpolated".to_string(),
        },
        RuntimeSetError::Value {
            path: value_path,
            message,
        } => LifecycleError::LifecycleActionInvalidLongForm {
            source_path: source_file.to_path_buf(),
            property: owner.clone(),
            action: "set".to_string(),
            message: format!("`{path}.{value_path}` is not a valid value: {message}"),
            fault: ShapeFault::of(ShapeRule::InvalidValue).name(format!("{path}.{value_path}")),
            source: None,
        },
        RuntimeSetError::Shell {
            path: value_path,
            command,
            message,
            syntax,
        } => LifecycleError::LifecycleActionInvalidLongForm {
            source_path: source_file.to_path_buf(),
            property: owner.clone(),
            action: "set".to_string(),
            message: format!("`{path}.{value_path}` is not a valid value: {message}"),
            fault: ShapeFault::of(ShapeRule::InvalidValue).name(format!("{path}.{value_path}")),
            source: Some(ActionExprError::ShellValue(Box::new(ShellValueError {
                property: format!("{path}.{value_path}"),
                command,
                message,
                syntax,
            }))),
        },
    })?;

    Ok(LifecycleAction {
        kind: LifecycleActionKind::RuntimeSet(set),
        no_error: false,
        path: path.clone(),
        call: None,
    })
}

/// Parse the `with:` value of a `proxy`, `retry`, or `prep` long form.
///
/// Accepts only a mapping. `{}` parses to an empty overlay, which the
/// transition treats identically to an omitted `with:`. `action` is the
/// directive's own path; diagnostics hang the `with`-rooted suffix off it.
fn parse_with(
    value: &serde_json::Value,
    source_file: &Path,
    action: &LifecyclePath,
    verb: &str,
) -> Result<WithOverlay, LifecycleError> {
    let property = action.to_string();
    let map = with_mapping_shape(value, source_file, &property)?;
    let authored: IndexMap<String, serde_json::Value> = map
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    WithOverlay::new(authored).map_err(|err| match err {
        WithOverlayError::DynamicKey(key) => with_dynamic_key_error(source_file, &property, &key),
        // A value that fails the shared action-value rule is the same authoring
        // fault as a bad value on any other parameter, so it reuses that
        // diagnostic rather than adding a `with`-specific variant.
        WithOverlayError::Value {
            path: value_path,
            message,
        } => LifecycleError::LifecycleActionInvalidLongForm {
            source_path: source_file.to_path_buf(),
            property: property.clone(),
            action: verb.to_string(),
            message: format!("`{property}.with.{value_path}` is not a valid value: {message}"),
            fault: ShapeFault::of(ShapeRule::InvalidValue).name(format!("{property}.with.{value_path}")),
            source: None,
        },
    })
}

/// Check the shape every `with:` shares — a task's and a `proxy`, `retry`, or
/// `prep` directive's — and return its mapping.
///
/// `property` is the owner's authored path (the directive, or the task; empty
/// for the task an external `kind: task` file is). A lone whole-value span is
/// [`LifecycleError::LifecycleWithWholeMapping`], checked before the generic
/// [`LifecycleError::LifecycleWithNotMapping`] (which `null` also raises), and
/// a key carrying a `{{ … }}` or `$( … )` span is
/// [`LifecycleError::LifecycleWithDynamicKey`]. Values are not judged here.
pub fn with_mapping_shape<'a>(
    value: &'a serde_json::Value,
    source_file: &Path,
    property: &str,
) -> Result<&'a serde_json::Map<String, serde_json::Value>, LifecycleError> {
    let Some(map) = value.as_object() else {
        // A lone whole-value span reads as "supply the entire mapping from one
        // expression". That is a named non-goal rather than a type error, so
        // it gets its own actionable diagnostic instead of the generic one.
        if let serde_json::Value::String(raw) = value {
            let trimmed = raw.trim();
            let spans = ExpressionFinder::find_all_plain(trimmed);
            if let Some(span) = spans.first()
                && spans.len() == 1
                && span.start == 0
                && span.end == trimmed.len()
            {
                return Err(LifecycleError::LifecycleWithWholeMapping {
                    source_path: source_file.to_path_buf(),
                    property: property.to_string(),
                    path: "with".to_string(),
                    raw: raw.clone(),
                });
            }
        }
        return Err(LifecycleError::LifecycleWithNotMapping {
            source_path: source_file.to_path_buf(),
            property: property.to_string(),
            path: "with".to_string(),
            actual: json_type_name(value).to_string(),
        });
    };
    if let Some(key) = map.keys().find(|key| is_dynamic_with_key(key)) {
        return Err(with_dynamic_key_error(source_file, property, key));
    }
    Ok(map)
}

/// Whether a `with:` key carries an interpolation span. Keys name target
/// frontmatter properties and are never interpolated.
pub fn is_dynamic_with_key(key: &str) -> bool {
    !ExpressionFinder::find_all_plain(key).is_empty() || key.contains("$(")
}

fn with_dynamic_key_error(source_file: &Path, property: &str, key: &str) -> LifecycleError {
    LifecycleError::LifecycleWithDynamicKey {
        source_path: source_file.to_path_buf(),
        // A dynamic key has no honest dotted representation — `with.{{ x }}`
        // would name a property that does not exist — so the path stays
        // rooted at `with` and the key travels in its own field.
        path: if is_safe_path_segment(key) {
            format!("with.{key}")
        } else {
            "with".to_string()
        },
        property: property.to_string(),
        key: key.to_string(),
    }
}

/// Whether `key` can be appended to a dotted property path without inventing
/// a path that reads as a different property.
fn is_safe_path_segment(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The authored counterpart of the value a [`StackParser`] walks, positioned
/// at the same node.
///
/// A host may parse a value a schema completed first: every missing or
/// `null` `no_error` then holds its default, `false`. This cursor tells the
/// parser which flags the author wrote. [`AuthoredOrder`] carries key order
/// only and cannot tell an authored `null` from a filled `false`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum AuthoredSource<'v> {
    /// The parsed value is itself authored.
    Input,
    /// The authored value at this node; `None` where nothing was authored.
    At(Option<&'v serde_json::Value>),
}

impl<'v> AuthoredSource<'v> {
    /// `None` is the parsed value itself; `Some` its authored counterpart.
    pub(crate) fn from_option(value: Option<&'v serde_json::Value>) -> Self {
        value.map_or(Self::Input, |value| Self::At(Some(value)))
    }

    /// The cursor at mapping key `key` of the current node.
    pub(crate) fn child(self, key: &str) -> Self {
        match self {
            Self::Input => Self::Input,
            Self::At(value) => Self::At(value.and_then(|value| value.as_object()?.get(key))),
        }
    }

    /// The cursor at list element `index` of the current node.
    pub(crate) fn at(self, index: usize) -> Self {
        match self {
            Self::Input => Self::Input,
            Self::At(value) => Self::At(value.and_then(|value| value.as_array()?.get(index))),
        }
    }

    /// The parsed value of `key` in `parsed` (the current node), when the
    /// author wrote it non-null; a written value the completion did not keep
    /// is read as authored.
    fn written<'p>(self, parsed: &'p serde_json::Map<String, serde_json::Value>, key: &str) -> Option<&'p serde_json::Value>
    where
        'v: 'p,
    {
        let parsed_value = parsed.get(key).filter(|value| !value.is_null());
        match self {
            Self::Input => parsed_value,
            Self::At(authored) => {
                let authored: &'p serde_json::Value =
                    authored.and_then(|value| value.get(key)).filter(|value| !value.is_null())?;
                Some(parsed_value.unwrap_or(authored))
            }
        }
    }

    /// The value of `key` in the current node as the author wrote it, `null`
    /// included; the parsed value where the authored one is not known.
    fn as_written<'p>(self, parsed: &'p serde_json::Map<String, serde_json::Value>, key: &str) -> Option<&'p serde_json::Value>
    where
        'v: 'p,
    {
        match self {
            Self::Input => parsed.get(key),
            Self::At(authored) => authored.and_then(|value| value.get(key)).or_else(|| parsed.get(key)),
        }
    }

    /// Whether `parsed` (the current node) holds nothing the author wrote:
    /// no key, or only a `no_error` that is not authored ([`Self::written`]).
    fn is_empty(self, parsed: &serde_json::Map<String, serde_json::Value>) -> bool {
        parsed.keys().all(|key| key == "no_error") && self.written(parsed, "no_error").is_none()
    }

    /// Whether the author wrote `key` in the current node at all, `null`
    /// included.
    fn has_key(self, parsed: &serde_json::Map<String, serde_json::Value>, key: &str) -> bool {
        match self {
            Self::Input => parsed.contains_key(key),
            Self::At(authored) => authored.and_then(|value| value.get(key)).is_some(),
        }
    }
}

use indexmap::IndexMap;

use simplified_schema::expression::{Token, lex_spanned, parse_spanned};

use super::*;
use super::actions::{LifecycleCall, LifecycleConditional, for_each_action, is_lifecycle_control_verb};
use super::error::{LifecycleCallFailure, LifecycleCallFailureKind};
use crate::markdown::compose::expression::{SpannedCallArgument, SpannedExpr, SpannedExprKind};
use super::authored_order::AuthoredOrder;
use super::registry::{ActionType, CoreEvent, EventRegistry, KeyResolution};
use crate::markdown::compose::context::merge::json_type_name;

/// Whether an action runs a shell command: a `shell` action, or a `set` whose
/// mapping holds a whole-value `$( … )`.
pub fn runs_a_shell(action: &LifecycleAction) -> bool {
    match &action.kind {
        LifecycleActionKind::Shell(_) => true,
        LifecycleActionKind::RuntimeSet(set) => set.has_shell_values(),
        _ => false,
    }
}

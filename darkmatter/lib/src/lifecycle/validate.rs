/// Rejects a `{{ … }}` span authored inside a quoted string literal on a
/// single-pass lifecycle surface.
///
/// Covers every surface a host evaluates exactly once: `loop.while` /
/// `loop.until`, and every surface [`walk_stack`] yields — `when` predicates
/// in both branches, action operands, and `set`/`with` values. A mixed string
/// (`"a {{ … }} b"`) rescans and resolves, and a short-form action body is a
/// synthesized literal, so neither is examined. Surfaces read authored text
/// from [`LifecycleSourceMap`], never the parsed `Expr` tree (spec D2,
/// Invariant 3).
///
/// Events are walked in [`LifecycleSignal::ALL`] order and the first lint
/// aborts.
///
/// ## Errors
///
/// - [`LifecycleError::LifecycleNestedSpanInLiteral`] for the first defect.
/// - [`LifecycleError::LifecycleInvalid`] when a parsed stack surface has no
///   authored source record — an internal inconsistency between the parser and
///   the source map, never a silent skip.
pub fn validate_no_nested_spans_in_literals(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    source_path: &Path,
) -> Result<(), LifecycleError> {
    let sources = LifecycleSourceMap::from_frontmatter(frontmatter);
    reject_nested_spans(&sources, lifecycle, source_path, |signal| Some(signal.property_name()))
}

/// [`validate_no_nested_spans_in_literals`] for a lifecycle parsed under
/// `registry`, whose events carry the host's names.
///
/// ## Errors
///
/// As [`validate_no_nested_spans_in_literals`].
pub fn validate_no_nested_spans_in_literals_in(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    source_path: &Path,
    registry: &super::registry::EventRegistry,
) -> Result<(), LifecycleError> {
    let sources = LifecycleSourceMap::from_frontmatter_in(frontmatter, registry);
    reject_nested_spans(&sources, lifecycle, source_path, |signal| registry.name_of(signal))
}

fn reject_nested_spans<'n>(
    sources: &LifecycleSourceMap,
    lifecycle: &LifecycleConfig,
    source_path: &Path,
    name: impl Fn(LifecycleSignal) -> Option<&'n str>,
) -> Result<(), LifecycleError> {
    let surfaces = event_surfaces(lifecycle);
    for signal in LifecycleSignal::ALL {
        let Some(event) = name(signal) else {
            continue;
        };
        if signal == LifecycleSignal::Loop {
            for predicate in ["while", "until"] {
                let path = LifecyclePath::root(event).field(predicate);
                if let Some(AuthoredValue::Text(text)) = sources.get(&path) {
                    reject_nested_span(source_path, &path.to_string(), text, true)?;
                }
            }
        }
        for (_, path, surface) in surfaces.iter().filter(|(owner, ..)| *owner == signal) {
            match sources.get(path) {
                Some(AuthoredValue::Text(text)) => {
                    reject_nested_span(source_path, &path.to_string(), text, surface.predicate)?;
                }
                Some(AuthoredValue::NonText) => {}
                None => {
                    return Err(LifecycleError::LifecycleInvalid {
                        property: path.to_string(),
                        message: "internal error: no authored source was recorded for this \
                                  lifecycle surface, so it cannot be checked for nested \
                                  interpolation"
                            .to_string(),
                        source_file: source_path.to_path_buf(),
                        unknown_field: None,
                        expected_fields: Vec::new(),
                        fault: ShapeFault::of(ShapeRule::MissingAuthoredSource),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Lint one authored scalar: a predicate is condition text as a whole; any
/// other surface is examined only when it is exactly one `{{ … }}` span.
fn reject_nested_span(
    source_path: &Path,
    property: &str,
    text: &str,
    predicate: bool,
) -> Result<(), LifecycleError> {
    let source = if predicate {
        text.to_string()
    } else {
        if !is_whole_value_span(text) {
            return Ok(());
        }
        let Some(span) = ExpressionFinder::find_all_plain(text).into_iter().next() else {
            return Ok(());
        };
        span.expression
    };
    let Some(lint) = lint_expression(&source).into_iter().next() else {
        return Ok(());
    };
    let ExpressionLintKind::NestedSpanInStringLiteral { literal, .. } = &lint.kind;
    Err(LifecycleError::LifecycleNestedSpanInLiteral {
        source_path: source_path.to_path_buf(),
        property: property.to_string(),
        literal: source[literal.clone()].to_string(),
        nested: source[lint.span.clone()].to_string(),
        suggestion: lint.suggestion,
    })
}

/// One lifecycle expression surface and what the design-time call check
/// finds in it at its site.
#[derive(Debug, Clone, PartialEq)]
pub struct LifecycleSurfaceCalls {
    pub signal: LifecycleSignal,
    /// The surface's authored path (`success[1].then[0].info.text`).
    pub property: LifecyclePath,
    /// Where the surface's authored scalar sits in the frontmatter.
    pub location: Vec<AuthoredSegment>,
    /// The authored scalar, which [`Self::checks`]' spans index.
    pub text: String,
    /// Every call whose category is not 1, with spans relative to the
    /// authored scalar.
    pub checks: Vec<PreparedCallCheck>,
}

/// The design-time call check of every lifecycle expression surface, each
/// typed at its own site, for composition and the editor alike.
///
/// Every surface [`walk_stack`] yields is checked, `when` predicates and
/// operands alike, in both branches of every conditional, from its authored
/// text. `err` is typed by the record contracts of the registry's host, when
/// it is built in. Its expressions are typed by the declared layer
/// [`lifecycle_declared_types`](super::shell_template::lifecycle_declared_types)
/// builds from `schema` and `registry`, with each event's globals as the
/// event declares them (an unavailable global has no type), narrowed by
/// every enclosing `when` on the side the surface is on.
///
/// A guard fact lives only inside its event's walk: it never reaches another
/// event, and an action that may write a subject
/// ([`action_writes`](super::actions::action_writes)) ends
/// every fact about that subject, its aliases, ancestors, and descendants
/// for the actions after it. A conditional's own `when` is typed before its
/// guard applies. Passive: nothing is evaluated and no handler runs.
///
/// Surfaces are returned in [`LifecycleSignal::ALL`] order, then authored
/// order; a surface with no authored text, or whose text does not parse
/// (the parser's to report), is omitted.
pub fn lifecycle_call_checks(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    registry: &super::registry::EventRegistry,
    schema: Option<&crate::markdown::schemas::EffectiveSchema>,
) -> Vec<LifecycleSurfaceCalls> {
    let event_types = crate::user_events::inspection::EventTypeCatalog::builtin(registry.host());
    lifecycle_call_checks_with_event_types(frontmatter, lifecycle, registry, schema, event_types)
}

/// [`lifecycle_call_checks`], typing `err` by `event_types` instead of a
/// built-in host's contracts. An editor supplies the contracts of an external
/// host, or of a document that declares error codes.
pub fn lifecycle_call_checks_with_event_types(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    registry: &super::registry::EventRegistry,
    schema: Option<&crate::markdown::schemas::EffectiveSchema>,
    event_types: Option<&crate::user_events::inspection::EventTypeCatalog>,
) -> Vec<LifecycleSurfaceCalls> {
    let sources = LifecycleSourceMap::from_frontmatter_in(frontmatter, registry);
    let declared = super::shell_template::lifecycle_declared_types(schema, registry);
    let declared = event_types.map_or(declared, |catalog| declared.with_event_types(catalog));
    let mut found = Vec::new();
    for signal in LifecycleSignal::ALL {
        let event = match registry.id_of(signal) {
            Some(id) => declared.with_binding_view(registry.globals(id)),
            None => declared,
        };
        // Each event starts from its declarations alone; guards narrow
        // inside the walk.
        let site = TypeScope::unguarded(&event);
        walk_stack_scoped(lifecycle.stack(signal), site, &mut |path, surface, scope| {
            let Some(AuthoredValue::Text(text)) = sources.get(path) else {
                return;
            };
            let mode = if surface.predicate {
                AuthoredMode::Expression
            } else {
                AuthoredMode::InterpolatedValue
            };
            let Ok(prepared) = prepare_value(&serde_json::Value::String(text.to_string()), mode) else {
                return;
            };
            found.push(LifecycleSurfaceCalls {
                signal,
                property: path.clone(),
                location: sources.location(path).unwrap_or_default().to_vec(),
                text: text.to_string(),
                checks: check_prepared_calls(&prepared, scope),
            });
        });
    }
    found
}

/// Rejects the first lifecycle call the design-time check proves wrong
/// (category 5) at its site ([`lifecycle_call_checks`]), exactly as
/// composition rejects the same call in the body under its `::block`
/// guards. An impossible branch keeps its incoming types, so a call no
/// value can satisfy is rejected even where its guard can never hold.
///
/// ## Returns
///
/// When nothing is rejected, one warning per finding the shared call
/// diagnostics show without `expressions.strict`
/// ([`CallCheck::diagnostics`](crate::markdown::compose::expression::CallCheck::diagnostics):
/// category 3 and always-false calls), in [`LifecycleSignal::ALL`] order and
/// then authored order. Each carries its shared record
/// ([`ComposeWarning::diagnostic`]), located in `authored` (the loaded
/// document text) when given and the scalar still decodes to its surface;
/// a located record retains its authored line and the text around it.
///
/// ## Errors
///
/// [`LifecycleError::LifecycleCallRejected`] for the first rejected call, in
/// [`LifecycleSignal::ALL`] order and then authored order. It carries the
/// call's shared category 5 record, located in `authored` exactly as a
/// warning is, and the warnings found before it in that order: every
/// earlier surface's, and those of its own surface that start before it.
pub fn reject_incompatible_calls(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    source_path: &Path,
    authored: Option<&str>,
    registry: &super::registry::EventRegistry,
    schema: Option<&crate::markdown::schemas::EffectiveSchema>,
) -> Result<Vec<ComposeWarning>, LifecycleError> {
    let site = LifecycleCallSite { source_path, authored, owner: &[] };
    reject_incompatible_calls_at(frontmatter, lifecycle, site, registry, schema)
}

/// Where the events a call check reads are written.
#[derive(Debug, Clone, Copy)]
pub struct LifecycleCallSite<'a> {
    /// The file that wrote them.
    pub source_path: &'a Path,
    /// That file's text, which locates a finding.
    pub authored: Option<&'a str>,
    /// The mapping in that file holding the event keys; empty for the
    /// document's root.
    pub owner: &'a [AuthoredSegment],
}

impl LifecycleCallSite<'_> {
    /// `property`, an event-rooted path, as the file writes it
    /// (`sequence[0].group.failure[0].warn.text`).
    fn property(&self, property: &LifecyclePath) -> String {
        let Some((first, rest)) = self.owner.split_first() else { return property.to_string() };
        let root = match first {
            AuthoredSegment::Key(key) => LifecyclePath::root(key.clone()),
            AuthoredSegment::Index(index) => LifecyclePath::root("").index(*index),
        };
        let owner = rest.iter().fold(root, |path, segment| match segment {
            AuthoredSegment::Key(key) => path.map_key(key.clone()),
            AuthoredSegment::Index(index) => path.index(*index),
        });
        format!("{owner}.{property}")
    }
}

/// [`reject_incompatible_calls`] for the events a container inside a
/// document writes: `frontmatter` is the mapping holding its event keys, and
/// `site` says where that mapping is written, so a finding names the property
/// as authored there.
///
/// ## Errors
///
/// As [`reject_incompatible_calls`].
pub fn reject_incompatible_calls_at(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    site: LifecycleCallSite<'_>,
    registry: &super::registry::EventRegistry,
    schema: Option<&crate::markdown::schemas::EffectiveSchema>,
) -> Result<Vec<ComposeWarning>, LifecycleError> {
    let LifecycleCallSite { source_path, authored, .. } = site;
    let surfaces = lifecycle_call_checks(frontmatter, lifecycle, registry, schema);
    let mut warnings = Vec::new();
    // `authored` is borrowed, so the text a site retains is copied once for
    // the whole check, and only when a finding is located in it.
    let retained = std::cell::OnceCell::new();
    let excerpt = |position: Option<(usize, usize)>| {
        let (line, column) = position?;
        let text: &std::sync::Arc<str> = retained.get_or_init(|| authored.map(std::sync::Arc::from)).as_ref()?;
        let caret = text.lines().nth(line - 1)?.char_indices().nth(column - 1).map(|(byte, _)| byte);
        crate::markdown::compose::expression::DiagnosticExcerpt::anchored_line(Some(source_path.to_path_buf()), text, line, Some(column), caret)
    };
    for surface in &surfaces {
        let rejected = surface
            .checks
            .iter()
            .filter_map(|found| found.check.rejection_diagnostic().map(|finding| (found, finding)))
            .min_by_key(|(_, finding)| finding.span.start);
        let Some((found, finding)) = rejected else {
            warnings.extend(surface_warnings(surface, site, usize::MAX, &excerpt));
            continue;
        };
        warnings.extend(surface_warnings(surface, site, finding.span.start, &excerpt));
        let position = surface.position(&finding, site);
        return Err(LifecycleError::LifecycleCallRejected {
            source_path: source_path.to_path_buf(),
            property: site.property(&surface.property),
            expression: found.expression.clone(),
            diagnostic: Box::new(finding.at(Some(source_path.to_path_buf()), position).with_excerpt(excerpt(position))),
            earlier: warnings,
            source: Box::new(ExpressionError::CallCheck(Box::new(found.check.clone()))),
        });
    }
    Ok(warnings)
}

/// The warnings of one lifecycle surface's checks that start before byte
/// `before` of its scalar, in position order; see
/// [`reject_incompatible_calls`].
fn surface_warnings(
    surface: &LifecycleSurfaceCalls,
    site: LifecycleCallSite<'_>,
    before: usize,
    excerpt: &dyn Fn(Option<(usize, usize)>) -> Option<crate::markdown::compose::expression::DiagnosticExcerpt>,
) -> Vec<ComposeWarning> {
    let source_path = site.source_path;
    let mut findings: Vec<_> = surface
        .checks
        .iter()
        .flat_map(|found| found.check.diagnostics(false).into_iter().map(move |finding| (found, finding)))
        .filter(|(_, finding)| finding.span.start < before)
        .collect();
    findings.sort_by_key(|(_, finding)| finding.span.start);
    findings
        .into_iter()
        .map(|(found, finding)| {
            let position = surface.position(&finding, site);
            let function = &found.check.function;
            let detail = finding.message.strip_prefix(&format!("{function}: ")).unwrap_or(&finding.message);
            let location = match position {
                Some((line, column)) => format!(" at {}:{line}:{column}", source_path.display()),
                None => format!(" in {}", source_path.display()),
            };
            let warning = ComposeWarning {
                source: Some(ComposeWarning::EXPRESSION_SOURCE.to_string()),
                code: Some(finding.code.to_string()),
                path: Some(source_path.to_path_buf()),
                line_number: position.map(|(line, _)| line),
                diagnostic: Some(Box::new(finding.at(Some(source_path.to_path_buf()), position).with_excerpt(excerpt(position)))),
                ..ComposeWarning::new(
                    "lifecycle",
                    format!("`{function}(…)` in lifecycle `{}`{location}: {detail}", site.property(&surface.property)),
                )
            };
            use crate::markdown::compose::expression::{ALWAYS_FALSE_CALL_CODE, UNCERTAIN_CALL_CODE};
            if [UNCERTAIN_CALL_CODE, ALWAYS_FALSE_CALL_CODE].contains(&finding.code) {
                crate::markdown::compose::report_diagnostics::document_events::defer_call(&warning, &found.check, &finding);
            }
            warning
        })
        .collect()
}

impl LifecycleSurfaceCalls {
    /// The one-based position of `finding`'s start in `site`'s file; `None`
    /// without its text, or when the scalar no longer decodes to this
    /// surface's text.
    fn position(
        &self,
        finding: &crate::markdown::compose::expression::ExpressionDiagnostic,
        site: LifecycleCallSite<'_>,
    ) -> Option<(usize, usize)> {
        use crate::markdown::compose::value_origin::ValuePathSegment;

        let loaded = site.authored?;
        let path = site
            .owner
            .iter()
            .chain(&self.location)
            .map(|segment| match segment {
                AuthoredSegment::Key(key) => ValuePathSegment::Key(key.clone()),
                AuthoredSegment::Index(index) => ValuePathSegment::Index(*index),
            })
            .collect();
        let whole_yaml = site.source_path.extension().is_some_and(|extension| {
            ["yaml", "yml", "json"].iter().any(|known| extension.eq_ignore_ascii_case(known))
        });
        let locate = if whole_yaml {
            crate::markdown::compose::locate_yaml_span
        } else {
            crate::markdown::compose::locate_frontmatter_span
        };
        let range = locate(
            loaded,
            path,
            &self.text,
            finding.span.start..finding.span.end,
        )?;
        crate::markdown::compose::expression::one_based_position(loaded, range.start)
    }
}

/// One expression surface [`walk_stack`] reaches.
#[derive(Clone, Copy)]
pub struct Surface<'a> {
    /// The parsed expression tree.
    pub expr: &'a Expr,
    /// A `when` predicate: condition text rather than an action value.
    pub predicate: bool,
}

/// Visit every expression surface of a stack, in authored order, through both
/// branches of every conditional.
///
/// This is the one walker every static check shares — nested-span lints,
/// `err` availability, binding validation, retired `_loop_*` reads, and shell
/// collection — so an
/// expression inside a branch, a `set` value, or a `with` value is never
/// missed. Each surface is named by its authored path: a guard is
/// `{item}.when`; an operand hangs off its action's verb path
/// (`failure[0].else[1].shell.command`, `start[0].say.text`,
/// `success[0].set.key`, `failure[0].retry.with.reason`).
pub fn walk_stack<'a>(
    nodes: &'a [LifecycleNode],
    visit: &mut impl FnMut(&LifecyclePath, Surface<'a>),
) {
    for node in nodes {
        match node {
            LifecycleNode::Action(action) => walk_action(&action.kind, &action.path, visit),
            LifecycleNode::Conditional(conditional) => {
                visit(
                    &conditional.path.field("when"),
                    Surface {
                        expr: &conditional.when,
                        predicate: true,
                    },
                );
                walk_stack(&conditional.then, visit);
                walk_stack(&conditional.otherwise, visit);
            }
        }
    }
}

/// [`walk_stack`] with the type scope at each surface: a conditional's
/// `when` under the scope that reaches it, its bodies under each side of
/// that guard ([`branch_scopes`]), and every action's surfaces before its own
/// writes end the facts they touch ([`scope_after_action`]). Returns the
/// scope that continues after `nodes`.
///
/// The fact rules are [`walk_scoped`](super::actions::walk_scoped)'s; this
/// walk reads the stack without changing it.
pub fn walk_stack_scoped<'a, 'd>(
    nodes: &'a [LifecycleNode],
    scope: TypeScope<'d>,
    visit: &mut impl FnMut(&LifecyclePath, Surface<'a>, &TypeScope<'d>),
) -> TypeScope<'d> {
    let mut scope = scope;
    for node in nodes {
        match node {
            LifecycleNode::Action(action) => {
                walk_action(&action.kind, &action.path, &mut |path, surface| visit(path, surface, &scope));
                scope = scope_after_action(&scope, action);
            }
            LifecycleNode::Conditional(conditional) => {
                let when = Surface {
                    expr: &conditional.when,
                    predicate: true,
                };
                visit(&conditional.path.field("when"), when, &scope);
                let (then_scope, else_scope) = branch_scopes(&scope, conditional);
                let then_end = walk_stack_scoped(&conditional.then, then_scope, visit);
                let else_end = walk_stack_scoped(&conditional.otherwise, else_scope, visit);
                scope = TypeScope::join(&then_end, &else_end);
            }
        }
    }
    scope
}

/// Visit every operand of one action body under its verb path `prefix`.
fn walk_action<'a>(
    kind: &'a LifecycleActionKind,
    prefix: &LifecyclePath,
    visit: &mut impl FnMut(&LifecyclePath, Surface<'a>),
) {
    let mut operand = |path: LifecyclePath, expr: &'a Expr| {
        visit(
            &path,
            Surface {
                expr,
                predicate: false,
            },
        );
    };
    match kind {
        LifecycleActionKind::LifecycleControl(control) => match control {
            LifecycleControlAction::Error { reason } => {
                if let Some(reason) = reason {
                    operand(prefix.field("reason"), reason);
                }
            }
            LifecycleControlAction::Proxy { target, with } => {
                operand(prefix.field("target"), target);
                // `with` values resolve when the directive fires, against the
                // same event-time surface as every other operand, so they are
                // scoped by the same static scans.
                for (key, value) in with.iter() {
                    walk_with_value(value, &prefix.field("with").map_key(key.as_str()), &mut operand);
                }
            }
            LifecycleControlAction::Retry {
                max_attempts,
                delay,
                with,
                ..
            } => {
                if let Some(max_attempts) = max_attempts {
                    operand(prefix.field("max_attempts"), max_attempts);
                }
                if let Some(delay) = delay {
                    operand(prefix.field("delay"), delay);
                }
                for (key, value) in with.iter() {
                    walk_with_value(value, &prefix.field("with").map_key(key.as_str()), &mut operand);
                }
            }
            LifecycleControlAction::Resume {
                message,
                max_attempts,
                delay,
                ..
            } => {
                operand(prefix.field("message"), message);
                if let Some(max_attempts) = max_attempts {
                    operand(prefix.field("max_attempts"), max_attempts);
                }
                if let Some(delay) = delay {
                    operand(prefix.field("delay"), delay);
                }
            }
            LifecycleControlAction::Defer { delay, reason } => {
                operand(prefix.field("delay"), delay);
                if let Some(reason) = reason {
                    operand(prefix.field("reason"), reason);
                }
            }
            LifecycleControlAction::Break { reason, .. } => {
                if let Some(reason) = reason {
                    operand(prefix.field("reason"), reason);
                }
            }
            LifecycleControlAction::Prep { target, with } => {
                operand(prefix.field("target"), target);
                for (key, value) in with.iter() {
                    walk_with_value(value, &prefix.field("with").map_key(key.as_str()), &mut operand);
                }
            }
            LifecycleControlAction::Stop | LifecycleControlAction::Skip => {}
        },
        LifecycleActionKind::Communication(comm) => operand(prefix.field("text"), &comm.text),
        // `create_new` and `gui` are literal booleans, never operands.
        LifecycleActionKind::Edit(edit) => operand(prefix.field("file"), &edit.file),
        LifecycleActionKind::Shell(shell) => {
            operand(prefix.field("command"), &shell.command);
            if let Some(on_error) = &shell.on_error {
                operand(prefix.field("on_error"), on_error);
            }
        }
        LifecycleActionKind::SideEffect(SideEffectAction { args, .. })
        | LifecycleActionKind::ExpressionFunction(ExpressionFunctionAction { args, .. }) => {
            for (i, arg) in args.iter().enumerate() {
                operand(prefix.field("arg").index(i), arg);
            }
        }
        LifecycleActionKind::RuntimeSet(set) => {
            for (key, value) in set.iter() {
                walk_with_value(value, &prefix.map_key(key.as_str()), &mut operand);
            }
        }
        // An ignored verb's operand was never parsed, so it has no surface.
        LifecycleActionKind::Ignored(_) => {}
    }
}

/// Visit every expression leaf of one `set`/`with` value tree, naming each by
/// its path below the key (e.g. `…with.metadata.area`, `…with.files[0]`).
fn walk_with_value<'a>(
    value: &'a WithValue,
    prefix: &LifecyclePath,
    operand: &mut impl FnMut(LifecyclePath, &'a Expr),
) {
    match value {
        // A shell value's `{{ … }}` spans are resolved, and late-binding roots
        // refused, when preflight fixes its command bytes.
        WithValue::Null | WithValue::Shell(_) => {}
        WithValue::Scalar(expr) => operand(prefix.clone(), expr),
        WithValue::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                walk_with_value(item, &prefix.index(i), operand);
            }
        }
        WithValue::Object(map) => {
            for (key, item) in map {
                walk_with_value(item, &prefix.map_key(key.as_str()), operand);
            }
        }
    }
}

/// Every surface of every configured event, with its owning signal, in
/// [`LifecycleSignal::ALL`] order.
pub fn event_surfaces(config: &LifecycleConfig) -> Vec<(LifecycleSignal, LifecyclePath, Surface<'_>)> {
    let mut surfaces = Vec::new();
    for signal in LifecycleSignal::ALL {
        walk_stack(config.stack(signal), &mut |path, surface| {
            surfaces.push((signal, path.clone(), surface));
        });
    }
    surfaces
}

/// Collects the shell commands reachable from every lifecycle stack, for
/// inclusion in the pre-flight shell whitelist audit.
///
/// Returns `(command, property_path)` pairs in deterministic order: events in
/// [`LifecycleSignal::ALL`] order, then authored order through both branches
/// of every conditional — a guard never hides a command from approval. Only
/// commands with statically known text are collected; an expression-driven
/// command depends on runtime state preflight cannot see.
///
/// `on_error` warning text retains its existing audit behavior; it is not an
/// executed command. Also collected are the preflight-resolved commands of every `set` shell
/// value. A command whose resolved bytes no longer read as a command (a value
/// inserted command syntax) is not collected: it may run only as its template,
/// which approval sees as a site. Each property path names the authored
/// location (e.g. `start[1].shell.command`).
pub fn collect_lifecycle_shell_commands(lifecycle: &LifecycleConfig) -> Vec<(String, String)> {
    collect_lifecycle_shell_commands_for(lifecycle, &LifecycleSignal::ALL)
}

/// [`collect_lifecycle_shell_commands`], restricted to `signals`.
pub fn collect_lifecycle_shell_commands_for(
    lifecycle: &LifecycleConfig,
    signals: &[LifecycleSignal],
) -> Vec<(String, String)> {
    let mut commands = Vec::new();
    for signal in LifecycleSignal::ALL.into_iter().filter(|signal| signals.contains(signal)) {
        for_each_action(lifecycle.stack(signal), &mut |action| match &action.kind {
            LifecycleActionKind::Shell(shell) => {
                let template_only = shell.template.as_ref().is_some_and(|site| site.resolved().is_none());
                let fields = (!template_only)
                    .then_some(("command", &shell.command))
                    .into_iter()
                    .chain(shell.on_error.as_ref().map(|on_error| ("on_error", on_error)));
                for (field, expr) in fields {
                    if let Some(literal) = expr_as_string_literal(expr) {
                        commands.push((literal, action.path.field(field).to_string()));
                    }
                }
            }
            // Only a value preflight resolved has known bytes; an unresolved
            // one contributes nothing and refuses to run.
            LifecycleActionKind::RuntimeSet(set) => {
                for (key, shell) in set.shell_values() {
                    let Some(resolved) = shell.resolved.as_ref() else {
                        continue;
                    };
                    let property = action.path.map_key(key.as_str()).to_string();
                    for command in resolved.commands() {
                        commands.push((command, property.clone()));
                    }
                }
            }
            _ => {}
        });
    }
    commands
}

/// Where `frontmatter` writes each shell text with a `{{ … }}` span that
/// preflight fixes before any event fires: a `shell` command, its `on_error`
/// text, and a `set` value's `$( … )`. A command written as one whole-value
/// span is not here, because the event evaluates it.
///
/// A value only an event knows, such as `err`, is refused in each of them.
pub fn preflight_shell_locations(
    frontmatter: &serde_json::Value,
    lifecycle: &LifecycleConfig,
    registry: &super::registry::EventRegistry,
) -> Vec<Vec<AuthoredSegment>> {
    let sources = LifecycleSourceMap::from_frontmatter_in(frontmatter, registry);
    let mut found = Vec::new();
    let mut note = |text: &str, path: super::LifecyclePath| {
        if text.contains("{{")
            && let Some(location) = sources.location(&path)
        {
            found.push(location.to_vec());
        }
    };
    for signal in LifecycleSignal::ALL {
        for_each_action(lifecycle.stack(signal), &mut |action| match &action.kind {
            LifecycleActionKind::Shell(shell) => {
                let fields = std::iter::once(("command", &shell.command))
                    .chain(shell.on_error.as_ref().map(|on_error| ("on_error", on_error)));
                for (field, expr) in fields {
                    if let Expr::StringLiteral(text) = expr {
                        note(text, action.path.field(field));
                    }
                }
            }
            LifecycleActionKind::RuntimeSet(set) => {
                for (key, shell) in set.shell_values() {
                    note(&shell.authored, action.path.map_key(key.as_str()));
                }
            }
            _ => {}
        });
    }
    found
}

/// Render an [`Expr`] to its literal string value when it is a string
/// literal, a bare variable, or a number/bool literal. `None` otherwise
/// (complex expressions are not collected — they depend on runtime state
/// not visible at pre-flight time).
fn expr_as_string_literal(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(s) => Some(s.clone()),
        Expr::Variable(v) => Some(v.clone()),
        Expr::NumberLiteral(n) => Some(n.to_string()),
        Expr::BoolLiteral(b) => Some(b.to_string()),
        _ => None,
    }
}

use super::*;
use super::actions::{WithValue, branch_scopes, for_each_action, scope_after_action};
use super::source_map::{AuthoredSegment, AuthoredValue, LifecycleSourceMap};
use crate::markdown::compose::ComposeWarning;
use crate::markdown::compose::expression::{
    AuthoredMode, ExpressionError, ExpressionLintKind, PreparedCallCheck, TypeScope, check_prepared_calls,
    is_whole_value_span, lint_expression, prepare_value,
};

/// Parse a short-form action, `{verb: value}`, into its typed body.
///
/// The value is classified into arguments: a scalar is one argument, an array
/// is one argument per element, and `null` or `[]` is none. A direct object is
/// rejected (object data passes through a whole-value interpolation). Arity
/// is validated against the verb's signature. `set` is not parsed here: its
/// mapping is always mutation data.
pub(super) fn parse_short_form(
    signal: LifecycleSignal,
    verb: &str,
    value: &serde_json::Value,
    source_file: &Path,
    property: &str,
) -> Result<LifecycleActionKind, LifecycleError> {
    // `break` and `prep` take one string operand at most; the generic
    // one-argument-per-element list reading would accept `break: [reason]`.
    if matches!(verb, "break" | "prep")
        && let serde_json::Value::Array(items) = value
        && !items.is_empty()
    {
        return Err(LifecycleError::LifecycleInvalidArgs {
            source_path: source_file.to_path_buf(),
            property: property.to_string(),
            action: verb.to_string(),
            message: format!(
                "`{verb}` takes a single string, not a list; use `{verb}: \"…\"` or the long form"
            ),
            fault: ShapeFault::of(ShapeRule::SingleString),
        });
    }
    let args = classify_positional_value(verb, value, source_file, property)?;
    validate_positional_arity_and_build(signal, verb, args, source_file, property)
}

/// Classify a positional action value into zero or more [`Expr`] arguments.
fn classify_positional_value(
    verb: &str,
    value: &serde_json::Value,
    source_file: &Path,
    property_name: &str,
) -> Result<Vec<Expr>, LifecycleError> {
    // The message names the operand the way the expression walker does
    // (`start[0].info.text`, `start[1].ensure_file.arg[1]`).
    let convert = |index: usize, item: &serde_json::Value| {
        // An `edit` target is text: a YAML number or boolean names a file by
        // its spelling (`edit: 5` opens `5`).
        let item = if verb == "edit" { edit_file_value(item) } else { std::borrow::Cow::Borrowed(item) };
        action_value_to_expr(&item).map_err(|source| {
            let operand = match positional_operand_field(verb) {
                Some(field) => format!("{property_name}.{field}"),
                None => format!("{property_name}.arg[{index}]"),
            };
            LifecycleError::LifecycleActionInvalidLongForm {
                source_path: source_file.to_path_buf(),
                property: property_name.to_string(),
                action: verb.to_string(),
                message: format!("`{operand}` is not a valid value: {source}"),
                fault: ShapeFault::of(ShapeRule::InvalidValue).name(operand),
                source: Some(source),
            }
        })
    };
    match value {
        serde_json::Value::Null => Ok(Vec::new()),
        serde_json::Value::String(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::Bool(_) => Ok(vec![convert(0, value)?]),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| convert(index, item))
            .collect(),
        serde_json::Value::Object(_) => Err(
            LifecycleError::LifecycleObjectDataThroughInterpolationPositional {
                source_path: source_file.to_path_buf(),
                property: property_name.to_string(),
                verb: verb.to_string(),
            },
        ),
    }
}

/// The named field a short-form verb's single positional operand fills, or
/// `None` when its operands are numbered `arg[k]` (side effects and
/// expression functions).
pub(super) fn positional_operand_field(verb: &str) -> Option<&'static str> {
    match verb {
        "error" => Some("reason"),
        "proxy" => Some("target"),
        "retry" => Some("max_attempts"),
        "resume" => Some("message"),
        "defer" => Some("delay"),
        "break" => Some("reason"),
        "prep" => Some("target"),
        "shell" => Some("command"),
        "edit" => Some("file"),
        _ if CommunicationChannel::from_verb(verb).is_some() => Some("text"),
        _ => None,
    }
}

/// Validate the positional argument count for `verb` and build the typed
/// action body.
pub(super) fn validate_positional_arity_and_build(
    signal: LifecycleSignal,
    verb: &str,
    args: Vec<Expr>,
    source_file: &Path,
    property_name: &str,
) -> Result<LifecycleActionKind, LifecycleError> {
    use LifecycleControlAction as A;

    // Lifecycle control verbs.
    let control = match verb {
        "stop" => {
            check_exact_positional_arity(verb, &args, 0, source_file, property_name)?;
            A::Stop
        }
        "skip" => {
            check_exact_positional_arity(verb, &args, 0, source_file, property_name)?;
            A::Skip
        }
        "error" => {
            check_optional_positional_arity(verb, &args, 0, 1, source_file, property_name)?;
            A::Error {
                reason: args.into_iter().next(),
            }
        }
        "proxy" => {
            check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
            A::Proxy {
                target: args.into_iter().next().expect("arity checked"),
                // Short form stays compact and carries no overlay; an author
                // who needs `with:` opts into long form.
                with: WithOverlay::default(),
            }
        }
        "retry" => {
            check_optional_positional_arity(verb, &args, 0, 1, source_file, property_name)?;
            A::Retry {
                max_attempts: args.into_iter().next(),
                backoff: None,
                delay: None,
                with: WithOverlay::default(),
            }
        }
        "resume" => {
            check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
            A::Resume {
                message: args.into_iter().next().expect("arity checked"),
                max_attempts: None,
                delay: None,
                backoff: None,
            }
        }
        "defer" => {
            check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
            A::Defer {
                delay: args.into_iter().next().expect("arity checked"),
                reason: None,
            }
        }
        "break" => {
            check_optional_positional_arity(verb, &args, 0, 1, source_file, property_name)?;
            A::Break {
                reason: args
                    .into_iter()
                    .next()
                    .map(|reason| break_reason(reason, source_file, property_name))
                    .transpose()?,
                code: 0,
            }
        }
        "prep" => {
            check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
            A::Prep {
                target: prep_target(args.into_iter().next().expect("arity checked"), source_file, property_name)?,
                with: WithOverlay::default(),
            }
        }
        _ => {
            // Not a control verb; fall through to communication / shell /
            // side-effect / expression-function dispatch.
            return build_non_control_positional_action(
                signal, verb, args, source_file, property_name,
            );
        }
    };

    Ok(LifecycleActionKind::LifecycleControl(control))
}

/// Build a positional action for verbs that are not lifecycle controls.
fn build_non_control_positional_action(
    _signal: LifecycleSignal,
    verb: &str,
    args: Vec<Expr>,
    source_file: &Path,
    property_name: &str,
) -> Result<LifecycleActionKind, LifecycleError> {
    // Communication channels.
    if let Some(channel) = CommunicationChannel::from_verb(verb) {
        check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
        return Ok(LifecycleActionKind::Communication(CommunicationAction {
            channel,
            text: args.into_iter().next().expect("arity checked"),
        }));
    }

    // Shell.
    if verb == "shell" {
        check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
        return Ok(LifecycleActionKind::Shell(ShellAction {
            authored_command: None,
            command: args.into_iter().next().expect("arity checked"),
            on_error: None,
            pre_resolved: false,
            template: None,
        }));
    }

    // `edit` takes exactly its target; `create_new` and `gui` need the long form.
    if verb == "edit" {
        check_exact_positional_arity(verb, &args, 1, source_file, property_name)?;
        return Ok(LifecycleActionKind::Edit(EditAction {
            file: edit_file(args.into_iter().next().expect("arity checked"), source_file, property_name)?,
            create_new: false,
            gui: None,
        }));
    }

    // Side-effect verbs.
    if let Some(signature) = side_effect_signature(verb) {
        check_positional_signature(verb, &args, signature, source_file, property_name)?;
        return Ok(LifecycleActionKind::SideEffect(SideEffectAction {
            verb: verb.to_string(),
            args,
        }));
    }

    // Expression-function verbs. A verb outside the catalog reaches here only
    // under a profile that admits it; its arity is left to the event.
    if let Some(signature) = expression_function_signature(verb) {
        check_positional_signature(verb, &args, signature, source_file, property_name)?;
    }
    Ok(LifecycleActionKind::ExpressionFunction(ExpressionFunctionAction {
        function: verb.to_string(),
        args,
    }))
}

/// Enforce an exact positional arity.
fn check_exact_positional_arity(
    verb: &str,
    args: &[Expr],
    expected: usize,
    source_file: &Path,
    property_name: &str,
) -> Result<(), LifecycleError> {
    if args.len() != expected {
        let message = if expected == 0 {
            format!("`{verb}` takes no arguments, got {}", args.len())
        } else if expected == 1 {
            format!("`{verb}` expects exactly 1 argument, got {}", args.len())
        } else {
            format!("`{verb}` expects exactly {expected} arguments, got {}", args.len())
        };
        return Err(LifecycleError::LifecycleWrongArity {
            source_path: source_file.to_path_buf(),
            property: property_name.to_string(),
            verb: verb.to_string(),
            message,
            fault: ShapeFault::of(ShapeRule::Arity).count(args.len()).bounds(expected, Some(expected)),
        });
    }
    Ok(())
}

/// Enforce a positional arity in the inclusive range `[min, max]`.
fn check_optional_positional_arity(
    verb: &str,
    args: &[Expr],
    min: usize,
    max: usize,
    source_file: &Path,
    property_name: &str,
) -> Result<(), LifecycleError> {
    if args.len() < min || args.len() > max {
        let message = if min == max {
            format!("`{verb}` expects exactly {min} argument(s), got {}", args.len())
        } else {
            format!(
                "`{verb}` expects {min} to {max} argument(s), got {}",
                args.len()
            )
        };
        return Err(LifecycleError::LifecycleWrongArity {
            source_path: source_file.to_path_buf(),
            property: property_name.to_string(),
            verb: verb.to_string(),
            message,
            fault: ShapeFault::of(ShapeRule::Arity).count(args.len()).bounds(min, Some(max)),
        });
    }
    Ok(())
}

/// Enforce that the positional argument count fits at least one overload of
/// a generated verb.
fn check_positional_signature(
    verb: &str,
    args: &[Expr],
    signature: &VerbSignature,
    source_file: &Path,
    property_name: &str,
) -> Result<(), LifecycleError> {
    let supplied = args.len();
    if signature.accepts_count(supplied) {
        return Ok(());
    }
    let message = match signature.overloads() {
        [only] => match (only.min_count(), only.max_count()) {
            (min, None) => format!(
                "`{verb}` requires at least {min} argument(s) (`{}`), got {supplied}",
                only.display()
            ),
            (min, Some(max)) if min == max => format!(
                "`{verb}` expects exactly {min} argument(s) (`{}`), got {supplied}",
                only.display()
            ),
            (min, Some(max)) => format!(
                "`{verb}` expects {min} to {max} argument(s) (`{}`), got {supplied}",
                only.display()
            ),
        },
        _ => format!(
            "`{verb}` has no overload that takes {supplied} argument(s); overloads: {}",
            signature.display_overloads()
        ),
    };
    let fault = ShapeFault::of(ShapeRule::Arity).count(supplied).signatures(signature.display_overloads());
    let fault = match signature.overloads() {
        [only] => fault.bounds(only.min_count(), only.max_count()),
        _ => fault,
    };
    Err(LifecycleError::LifecycleWrongArity {
        source_path: source_file.to_path_buf(),
        property: property_name.to_string(),
        verb: verb.to_string(),
        message,
        fault,
    })
}

/// Suggest a known lifecycle verb that is close to the unknown `verb`.
pub fn did_you_mean_verb(verb: &str) -> Option<&'static str> {
    closest_spelling(verb, all_lifecycle_verbs())
}

/// The candidate closest to the unknown `word` by case-insensitive edit
/// distance, within a third of the word's length (at least 2). The first of
/// equally close candidates wins.
pub fn closest_spelling(
    word: &str,
    candidates: impl IntoIterator<Item = &'static str>,
) -> Option<&'static str> {
    use crate::catalog::levenshtein;

    let normalized = word.to_lowercase();
    let threshold = (normalized.chars().count() / 3).max(2);
    let mut best: Option<(usize, &'static str)> = None;
    for candidate in candidates {
        let distance = levenshtein(&normalized, &candidate.to_lowercase());
        if distance <= threshold {
            if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, candidate));
            }
        }
    }
    best.map(|(_, candidate)| candidate)
}

/// Convert a raw action parameter value into a Darkmatter `Expr` using the
/// single lifecycle evaluation rule.
///
/// - Strings are stored as [`Expr::StringLiteral`] unless the trimmed value is
///   exactly one `{{ … }}` interpolation span, in which case the inner
///   expression is parsed and its typed result is preserved (e.g. `{{ true }}`
///   becomes a bool, `{{ 3 }}` a number, `{{ payload }}` a variable reference
///   whose runtime value may be an object/array).
/// - Mixed text (`"status {{ fm.title }}"`) stays a literal template, but every
///   span in it is parsed here, so a syntax error is an authoring error in any
///   branch rather than an event-time surprise. Spans are never evaluated: a
///   span that parses but would fail to evaluate is accepted.
/// - YAML numeric and boolean scalars become [`Expr::NumberLiteral`] and
///   [`Expr::BoolLiteral`].
/// - Direct YAML objects and arrays are rejected; object/array data must be
///   passed through a whole-value interpolation span such as `{{ payload }}`.
///
/// The `when`/`until`/`while` keys are **not** action parameters — they remain
/// expressions parsed by [`parse`] and judged by truthiness.
pub fn action_value_to_expr(value: &serde_json::Value) -> Result<Expr, ActionExprError> {
    match value {
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(Expr::StringLiteral(String::new()));
            }

            let spans = ExpressionFinder::find_all_plain(trimmed);
            if let Some(span) = spans.first()
                && spans.len() == 1
                && span.start == 0
                && span.end == trimmed.len()
            {
                // Whole-value expansion: preserve the expression's typed value,
                // and its typed parse error when it fails.
                Ok(parse(&span.expression).map_err(|e| ActionExprError::Parse(Box::new(e)))?)
            } else {
                for span in spans {
                    parse(&span.expression).map_err(|source| {
                        ActionExprError::SpanParse(Box::new(SpanParseError {
                            expression: span.expression.trim().to_string(),
                            source,
                        }))
                    })?;
                }
                Ok(Expr::StringLiteral(s.clone()))
            }
        }
        serde_json::Value::Number(n) => {
            let f = n
                .as_f64()
                .ok_or_else(|| ActionExprError::Invalid(format!("unsupported number `{n}`")))?;
            Ok(Expr::NumberLiteral(f))
        }
        serde_json::Value::Bool(b) => Ok(Expr::BoolLiteral(*b)),
        serde_json::Value::Null => Err(ActionExprError::Invalid(
            "null values are not supported as action parameters; use a whole-value `{{ null }}` interpolation to pass null"
                .to_string(),
        )),
        other => Err(ActionExprError::Invalid(format!(
            "{} values are not supported as action parameters; pass object/array data through a whole-value `{{{{ ... }}}}` interpolation",
            json_type_name(other)
        ))),
    }
}

/// Build a typed action body from a long-form verb and its named parameters.
///
/// Long form exposes per-verb named parameters the short form cannot carry
/// (e.g. `shell`'s `on_error`, `retry`'s `backoff`, `set_frontmatter`'s
/// `file`/`prop`/`value`). `property` is the action's authored path.
pub(super) fn build_action_from_params(
    signal: LifecycleSignal,
    verb: &str,
    params: Vec<(String, Expr)>,
    with: Option<WithOverlay>,
    source_file: &Path,
    property: &str,
) -> Result<LifecycleActionKind, LifecycleError> {
    // Params are consumed via `params_map.remove(...)` as each verb reads its
    // known keys; any leftovers are reported by `reject_extra_params`.
    let mut params_map = params.into_iter().collect::<std::collections::HashMap<_, _>>();

    // Lifecycle control actions.
    if let Some(control) =
        parse_lifecycle_control_long(verb, &mut params_map, with, signal, source_file, property)?
    {
        reject_extra_params(control.verb(), &params_map, property, source_file)?;
        return Ok(LifecycleActionKind::LifecycleControl(control));
    }

    // Communication actions: one payload parameter, `text`.
    if let Some(channel) = CommunicationChannel::from_verb(verb) {
        let text = params_map.remove("text").ok_or_else(|| {
            LifecycleError::LifecycleActionInvalidLongForm {
                source_path: source_file.to_path_buf(),
                property: property.to_string(),
                action: verb.to_string(),
                message: format!("`{verb}` requires a `text` parameter"),
                fault: ShapeFault::of(ShapeRule::MissingParameter).names(["text"]),
                source: None,
            }
        })?;
        reject_extra_params(verb, &params_map, property, source_file)?;
        return Ok(LifecycleActionKind::Communication(CommunicationAction { channel, text }));
    }

    // Shell action: `command` required, `on_error` optional.
    if verb == "shell" {
        let command = params_map.remove("command").ok_or_else(|| {
            LifecycleError::LifecycleActionInvalidLongForm {
                source_path: source_file.to_path_buf(),
                property: property.to_string(),
                action: verb.to_string(),
                message: "`shell` requires a `command` parameter".to_string(),
                fault: ShapeFault::of(ShapeRule::MissingParameter).names(["command"]),
                source: None,
            }
        })?;
        let on_error = params_map.remove("on_error");
        reject_extra_params(verb, &params_map, property, source_file)?;
        return Ok(LifecycleActionKind::Shell(ShellAction {
            authored_command: None,
            command,
            on_error,
            pre_resolved: false,
            template: None,
        }));
    }

    // `edit`: `file` required. `create_new` and `gui` arrive only as boolean
    // literals, already converted by `parse_long_form`, which drops a `null`
    // one: `create_new` then defaults to false and `gui` states no preference.
    if verb == "edit" {
        let file = params_map.remove("file").ok_or_else(|| LifecycleError::LifecycleInvalidArgs {
            source_path: source_file.to_path_buf(),
            property: property.to_string(),
            action: verb.to_string(),
            message: "`edit` requires a `file` parameter".to_string(),
            fault: ShapeFault::of(ShapeRule::MissingParameter).names(["file"]),
        })?;
        let flag = |expr: Option<Expr>| match expr {
            Some(Expr::BoolLiteral(flag)) => Some(flag),
            None => None,
            Some(other) => unreachable!("`edit` flags are checked to be boolean literals, got `{other}`"),
        };
        let create_new = flag(params_map.remove("create_new")).unwrap_or(false);
        let gui = flag(params_map.remove("gui"));
        reject_extra_params(verb, &params_map, property, source_file)?;
        return Ok(LifecycleActionKind::Edit(EditAction {
            file: edit_file(file, source_file, &format!("{property}.file"))?,
            create_new,
            gui,
        }));
    }

    // Expression-function actions with concrete named parameters. Variadic
    // functions (`and`, `or`) are positional-only and reject long form.
    if let Some(signature) = expression_function_signature(verb) {
        if signature.is_variadic() {
            return Err(LifecycleError::LifecycleExpressionFunctionKeyValueUnsupported {
                source_path: source_file.to_path_buf(),
                property: property.to_string(),
                verb: verb.to_string(),
            });
        }
        let args =
            collect_named_signature_args(verb, signature, &mut params_map, property, source_file)?;
        reject_extra_params(verb, &params_map, property, source_file)?;
        return Ok(LifecycleActionKind::ExpressionFunction(ExpressionFunctionAction {
            function: verb.to_string(),
            args,
        }));
    }

    // Side-effect action: any remaining verb with named params. The
    // Darkmatter catalog is the authority. For a verb with a known signature
    // the named params select one overload and are reordered into its
    // positional call order so the executor can dispatch positionally. For an unknown verb we keep the params in alphabetical
    // key order for deterministic storage; the executor surfaces it as an
    // unknown side effect at runtime.
    if let Some(signature) = side_effect_signature(verb) {
        let args =
            collect_named_signature_args(verb, signature, &mut params_map, property, source_file)?;
        reject_extra_params(verb, &params_map, property, source_file)?;
        return Ok(LifecycleActionKind::SideEffect(SideEffectAction {
            verb: verb.to_string(),
            args,
        }));
    }

    let mut named: Vec<(String, Expr)> = params_map.into_iter().collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    let args = named.into_iter().map(|(_, v)| v).collect();
    Ok(LifecycleActionKind::SideEffect(SideEffectAction {
        verb: verb.to_string(),
        args,
    }))
}

/// Parse a long-form lifecycle control action by named parameters.
fn parse_lifecycle_control_long(
    verb: &str,
    params: &mut std::collections::HashMap<String, Expr>,
    with: Option<WithOverlay>,
    signal: LifecycleSignal,
    source_file: &Path,
    property: &str,
) -> Result<Option<LifecycleControlAction>, LifecycleError> {
    use LifecycleControlAction as A;
    let invalid_args = |message: String, fault: ShapeFault| LifecycleError::LifecycleInvalidArgs {
        source_path: source_file.to_path_buf(),
        property: property.to_string(),
        action: verb.to_string(),
        message,
        fault,
    };
    let missing = |name: &str| ShapeFault::of(ShapeRule::MissingParameter).names([name]);

    let control = match verb {
        "stop" => A::Stop,
        "skip" => A::Skip,
        "error" => A::Error {
            reason: params.remove("reason"),
        },
        "proxy" => A::Proxy {
            target: params.remove("target").ok_or_else(|| {
                invalid_args("`proxy` requires a `target` parameter".to_string(), missing("target"))
            })?,
            // An omitted `with:` and an authored `with: {}` are the same empty
            // overlay.
            with: with.unwrap_or_default(),
        },
        "retry" => A::Retry {
            max_attempts: params.remove("max_attempts"),
            backoff: recovery_backoff(verb, params.remove("backoff"), source_file, property)?,
            delay: recovery_delay(verb, params.remove("delay"), signal, source_file, property)?,
            with: with.unwrap_or_default(),
        },
        "resume" => A::Resume {
            message: params.remove("message").ok_or_else(|| {
                invalid_args("`resume` requires a `message` parameter".to_string(), missing("message"))
            })?,
            max_attempts: params.remove("max_attempts"),
            delay: recovery_delay(verb, params.remove("delay"), signal, source_file, property)?,
            backoff: recovery_backoff(verb, params.remove("backoff"), source_file, property)?,
        },
        "defer" => A::Defer {
            delay: params.remove("delay").ok_or_else(|| {
                invalid_args("`defer` requires a `delay` parameter".to_string(), missing("delay"))
            })?,
            reason: params.remove("reason"),
        },
        "break" => A::Break {
            reason: params
                .remove("reason")
                .map(|reason| break_reason(reason, source_file, property))
                .transpose()?,
            code: match params.remove("code") {
                None => 0,
                Some(code) => break_code(&code).ok_or_else(|| {
                    invalid_args(
                        format!("`break.code` must be an integer from 0 to 255, got `{code}`"),
                        ShapeFault::of(ShapeRule::BreakCode).value(code.to_string()),
                    )
                })?,
            },
        },
        "prep" => A::Prep {
            target: prep_target(
                params.remove("target").ok_or_else(|| {
                    invalid_args("`prep` requires a `target` parameter".to_string(), missing("target"))
                })?,
                source_file,
                property,
            )?,
            // An omitted `with:` and an authored `with: {}` are the same empty
            // overlay, as for `proxy`.
            with: with.unwrap_or_default(),
        },
        _ => return Ok(None),
    };
    Ok(Some(control))
}

/// A `retry` or `resume` backoff: the literal `fixed` or `exponential`. A
/// computed value is refused, since the strategy is fixed when the document is
/// prepared.
fn recovery_backoff(
    verb: &str,
    backoff: Option<Expr>,
    source_file: &Path,
    property: &str,
) -> Result<Option<RetryBackoff>, LifecycleError> {
    let Some(expr) = backoff else {
        return Ok(None);
    };
    let parsed = match &expr {
        Expr::StringLiteral(text) if !super::executor::is_template_operand(&expr) => RetryBackoff::parse(text),
        _ => None,
    };
    let raw = match &expr {
        Expr::StringLiteral(text) => text.clone(),
        Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => expr.to_string(),
        other => format!("{{{{ {other} }}}}"),
    };
    parsed.map(Some).ok_or_else(|| LifecycleError::LifecycleInvalidArgs {
        source_path: source_file.to_path_buf(),
        property: property.to_string(),
        action: verb.to_string(),
        message: format!("`{verb}.backoff` must be `fixed` or `exponential`, got `{raw}`"),
        fault: ShapeFault::of(ShapeRule::RetryBackoff).value(raw.as_str()),
    })
}

/// A `retry` or `resume` delay: a positive duration literal, checked here, or
/// an interpolation, checked when the action fires. A number or boolean is
/// refused, since a delay names its unit.
fn recovery_delay(
    verb: &str,
    delay: Option<Expr>,
    signal: LifecycleSignal,
    source_file: &Path,
    property: &str,
) -> Result<Option<Expr>, LifecycleError> {
    let Some(expr) = delay else {
        return Ok(None);
    };
    match &expr {
        Expr::StringLiteral(text) if !super::executor::is_template_operand(&expr) => {
            super::duration::parse_positive_duration(text).map_err(|source| LifecycleError::LifecycleInvalidDuration {
                source_path: source_file.to_path_buf(),
                property: format!("{property}.delay"),
                event: signal.property_name().to_string(),
                source,
            })?;
        }
        Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => {
            let actual = if matches!(expr, Expr::NumberLiteral(_)) { "number" } else { "boolean" };
            return Err(LifecycleError::LifecycleInvalidArgs {
                source_path: source_file.to_path_buf(),
                property: property.to_string(),
                action: verb.to_string(),
                message: format!("`{verb}.delay` must be a duration string such as \"30s\", got a {actual}"),
                fault: ShapeFault::of(ShapeRule::DelayType).actual_type(actual),
            });
        }
        _ => {}
    }
    Ok(Some(expr))
}

/// A `break` reason is text: a literal (`""` included) or an interpolation.
fn break_reason(reason: Expr, source_file: &Path, property: &str) -> Result<Expr, LifecycleError> {
    match reason {
        Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => Err(LifecycleError::LifecycleInvalidArgs {
            source_path: source_file.to_path_buf(),
            property: property.to_string(),
            action: "break".to_string(),
            message: format!("`break.reason` must be a string, got `{reason}`"),
            fault: ShapeFault::of(ShapeRule::BreakReason).value(reason.to_string()),
        }),
        reason => Ok(reason),
    }
}

/// The `0..=255` integer a `break.code` expression is, if it is one. The long
/// form only passes a YAML number here; a string, `null`, or a collection was
/// refused before it became an expression.
fn break_code(code: &Expr) -> Option<u8> {
    match code {
        Expr::NumberLiteral(value) if value.fract() == 0.0 && (0.0..=255.0).contains(value) => {
            Some(*value as u8)
        }
        _ => None,
    }
}

/// A `prep` target is a non-empty file reference or an interpolation.
fn prep_target(target: Expr, source_file: &Path, property: &str) -> Result<Expr, LifecycleError> {
    let (message, fault) = match &target {
        Expr::StringLiteral(text) if text.trim().is_empty() => (
            "`prep.target` cannot be empty; name the document, group, or sequence to run".to_string(),
            ShapeFault::of(ShapeRule::PrepTargetEmpty),
        ),
        Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => (
            format!("`prep.target` must be a file reference string, got `{target}`"),
            ShapeFault::of(ShapeRule::PrepTargetType).value(target.to_string()),
        ),
        _ => return Ok(target),
    };
    Err(LifecycleError::LifecycleInvalidArgs {
        source_path: source_file.to_path_buf(),
        property: property.to_string(),
        action: "prep".to_string(),
        message,
        fault,
    })
}

/// An `edit` target is a non-blank text, number, or boolean literal, or an
/// interpolation; a number or boolean names a file by its text when the
/// action runs. A non-blank string literal is kept byte-for-byte. `property` locates the operand itself: the
/// verb for the short form, its `file` key for the long form.
fn edit_file(file: Expr, source_file: &Path, property: &str) -> Result<Expr, LifecycleError> {
    let Some(message) = edit_file_problem(&file) else {
        return Ok(file);
    };
    Err(LifecycleError::LifecycleInvalidArgs {
        source_path: source_file.to_path_buf(),
        property: property.to_string(),
        action: "edit".to_string(),
        message: message.to_string(),
        fault: ShapeFault::of(ShapeRule::EditFileBlank),
    })
}

/// An `edit` target converted as the shared conversion engine converts a
/// value for a `string` parameter: a number or boolean becomes its text
/// (`5` → `"5"`, `true` → `"true"`); every other value is returned as
/// written, for the target rules to judge. The parser applies it to the
/// authored value and the executor to the value an expression produced, so
/// `edit: 5` and `edit: "{{ number }}"` with `number: 5` both open `5`.
pub(crate) fn edit_file_value(value: &serde_json::Value) -> std::borrow::Cow<'_, serde_json::Value> {
    if !matches!(value, serde_json::Value::Number(_) | serde_json::Value::Bool(_)) {
        return std::borrow::Cow::Borrowed(value);
    }
    match bind(&Shape::text(), value) {
        Ok(bound) => std::borrow::Cow::Owned(bound.value().clone()),
        Err(_) => std::borrow::Cow::Borrowed(value),
    }
}

/// Why the lifecycle parser refuses `file` as an `edit` target, if it does:
/// only a blank literal. A constant number or boolean (`"{{ 5 }}"`) is
/// accepted, as the authored scalar is, and converted when the action runs.
pub(crate) fn edit_file_problem(file: &Expr) -> Option<&'static str> {
    match file {
        Expr::StringLiteral(text) if text.trim().is_empty() => Some("`edit.file` must not be blank"),
        _ => None,
    }
}

/// Why the lifecycle parser refuses the authored `edit` target `value`, if it
/// does. Schema validation reports the same verdict at the operand.
pub(crate) fn edit_target_problem(value: &serde_json::Value) -> Option<&'static str> {
    let target = action_value_to_expr(&edit_file_value(value)).ok()?;
    edit_file_problem(&target)
}

/// A literal Boolean flag (`no_error`, `edit.create_new`, `edit.gui`) read
/// through the shared conversion engine: `null` is no value, a YAML boolean
/// is kept, and boolean-like text (`"yes"`, `"false"`) converts. A native
/// number never becomes a boolean, and a `{{ … }}` template is refused: flags
/// are literals, never evaluated.
///
/// ## Errors
///
/// The message the parser and schema validation both report for `name`.
pub(crate) fn literal_flag(name: &str, value: &serde_json::Value) -> Result<Option<bool>, (String, ShapeFault)> {
    if value.is_null() {
        return Ok(None);
    }
    let shape = Shape::boolean();
    if check_exact(&shape, value).is_ok() {
        return Ok(value.as_bool());
    }
    match bind(&shape, value) {
        Ok(bound) => Ok(bound.value().as_bool()),
        Err(_) => Err((
            format!("`{name}` must be a boolean, got {}", json_type_name(value)),
            ShapeFault::of(ShapeRule::FlagType).name(name).actual_type(json_type_name(value)),
        )),
    }
}

/// Why the lifecycle parser refuses `value` for `edit`'s long-form `key`, if
/// it does: `create_new` and `gui` are literal flags ([`literal_flag`]), so a
/// number, a list, or a template is refused, while `null` is no value.
pub(crate) fn edit_flag_problem(key: &str, value: &serde_json::Value) -> Option<String> {
    if !matches!(key, "create_new" | "gui") {
        return None;
    }
    literal_flag(&format!("edit.{key}"), value).err().map(|(message, _)| message)
}

/// Collect key/value action arguments in the positional order of the one
/// overload their keys select ([`VerbSignature::select_named`]).
///
/// A long form that selects no overload is a parse-time error naming the
/// missing required parameter(s) of the closest overload, the parameter(s) no
/// overload names, or the overloads when the keys mix several of them.
fn collect_named_signature_args(
    verb: &str,
    signature: &VerbSignature,
    params_map: &mut std::collections::HashMap<String, Expr>,
    property: &str,
    source_file: &Path,
) -> Result<Vec<Expr>, LifecycleError> {
    let keys: Vec<&str> = params_map.keys().map(String::as_str).collect();
    let overload = signature.select_named(&keys).map_err(|mismatch| {
        let several = signature.overloads().len() > 1;
        let overloads = signature.display_overloads();
        let (message, fault) = match mismatch {
            LongFormMismatch::Missing { overload, missing } if several => (
                format!("`{verb}` is missing required parameter(s): {} (overload `{}`)", missing.join(", "), overload.display()),
                ShapeFault::of(ShapeRule::MissingParameter).names(missing.iter().map(ToString::to_string)).signatures(overload.display().to_string()),
            ),
            LongFormMismatch::Missing { missing, .. } => (
                format!("`{verb}` is missing required parameter(s): {}", missing.join(", ")),
                ShapeFault::of(ShapeRule::MissingParameter).names(missing.iter().map(ToString::to_string)),
            ),
            LongFormMismatch::Unknown(unknown) => (
                format!("unknown parameter(s): {}; `{verb}` takes {overloads}", unknown.join(", ")),
                ShapeFault::of(ShapeRule::UnknownParameter).names(unknown.iter().map(ToString::to_string)).signatures(overloads),
            ),
            LongFormMismatch::Unrelated => {
                let mut keys = keys.clone();
                keys.sort_unstable();
                (
                    format!("no overload of `{verb}` takes {} together; overloads: {overloads}", keys.join(", ")),
                    ShapeFault::of(ShapeRule::NoOverload).names(keys.iter().copied()).signatures(overloads),
                )
            }
        };
        LifecycleError::LifecycleActionInvalidLongForm {
            source_path: source_file.to_path_buf(),
            property: property.to_string(),
            action: verb.to_string(),
            message,
            fault,
            source: None,
        }
    })?;
    Ok(overload.names().filter_map(|name| params_map.remove(name)).collect())
}

/// Reject leftover parameters after a long-form action consumes its known
/// keys (so typos surface as parse-time errors).
fn reject_extra_params(
    verb: &str,
    leftovers: &std::collections::HashMap<String, Expr>,
    property: &str,
    source_file: &Path,
) -> Result<(), LifecycleError> {
    if leftovers.is_empty() {
        return Ok(());
    }
    let mut keys: Vec<&str> = leftovers.keys().map(String::as_str).collect();
    keys.sort_unstable();
    Err(LifecycleError::LifecycleActionInvalidLongForm {
        source_path: source_file.to_path_buf(),
        property: property.to_string(),
        action: verb.to_string(),
        message: format!("unknown parameter(s): {}", keys.join(", ")),
        fault: ShapeFault::of(ShapeRule::UnknownParameter).names(keys.iter().copied()),
        source: None,
    })
}

use super::*;
use super::actions::{LongFormMismatch, VerbSignature};
use crate::markdown::compose::context::merge::json_type_name;
use simplified_schema::coercion::{Shape, bind, check_exact};

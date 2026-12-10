//! Passive admission of template expressions.
//!
//! Every expression is checked before anything is evaluated, in branches that
//! would not run included: its roots and members against the declared facts,
//! its calls against the pure built-in registry, and its reads of source
//! coordinates, in the record's locations and in declared detail members.
//! The detail reads it makes are recorded for usage accounting.

use std::collections::HashSet;

use renderable::tree::{NodeKind, RenderNode};
use serde_json::Value;
use simplified_schema::{PropertyAtom, PropertyDef, SchemaShape, SimplifiedSchema, SimplifiedType, TypeExpr};

use super::{Slot, TemplateError, TemplateReason};
use crate::markdown::compose::expression::call_binding::{CallBindingError, SignatureProblem};
use crate::markdown::compose::expression::functions::{self, SlotClass};
use crate::markdown::compose::expression::{BindingPattern, CallArgument, ComparisonOp, Expr, ExpressionFinder, ObjectEntry};

/// The name of the template intrinsic quoting the captured authored value.
pub(super) const TEMPLATE_VALUE: &str = "template_value";

/// One step of a canonical read path below `err`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Seg {
    Key(String),
    Index(usize),
}

/// What an expression may read where it is written.
#[derive(Debug, Clone)]
pub(super) struct Scope<'a> {
    shape: &'a SimplifiedSchema,
    /// The canonical path of one item of the enclosing `::map` source, bound to `i`.
    item: Option<Vec<Seg>>,
    /// Callback locals, innermost last; `None` when the local's source is
    /// not a declared path, so its members cannot be typed or attributed.
    locals: Vec<(String, Option<Vec<Seg>>)>,
    /// The cause code an enclosing condition proves with an exact comparison.
    cause: Option<String>,
}

impl<'a> Scope<'a> {
    pub(super) fn new(shape: &'a SimplifiedSchema) -> Self {
        Self { shape, item: None, locals: Vec::new(), cause: None }
    }

    pub(super) fn with_item(&self, item: Vec<Seg>) -> Self {
        Self { item: Some(item), ..self.clone() }
    }

    pub(super) fn with_cause(&self, cause: Option<String>) -> Self {
        match cause {
            Some(code) => Self { cause: Some(code), ..self.clone() },
            None => self.clone(),
        }
    }

    pub(super) fn shape(&self) -> &'a SimplifiedSchema {
        self.shape
    }
}

/// Prepare one title or body fragment: every expression is parsed and
/// admitted, then replaced by a marker that evaluation fills with literal text.
pub(super) fn prepare(text: &str, scope: &Scope<'_>, title: bool, reads: &mut Vec<String>) -> Result<(String, Vec<Slot>), TemplateError> {
    if title {
        let trimmed = text.trim_start();
        if trimmed.strip_prefix("::").is_some_and(|rest| rest.starts_with(|ch: char| ch.is_ascii_alphabetic())) {
            let keyword = trimmed.split_whitespace().next().unwrap_or(trimmed).to_string();
            return Err(located("directive/not-allowed", true, text.len() - trimmed.len(), TemplateReason::ForbiddenDirective, Some(keyword),
                "a title is plain text and admits no directive"));
        }
    } else {
        for (event, span) in pulldown_cmark::Parser::new(text).into_offset_iter() {
            if matches!(event, pulldown_cmark::Event::Html(_) | pulldown_cmark::Event::InlineHtml(_)) {
                return Err(located("expression/not-allowed", false, span.start, TemplateReason::UnsafeSubstitution, None,
                    "HTML and embedded tree markers are forbidden"));
            }
        }
    }
    let finder = ExpressionFinder::new(text);
    let excluded = if title { &[][..] } else { finder.code_regions() };
    let scan = if title { ExpressionFinder::scan_plain(text) } else { finder.scan() };
    for (start, _) in text.match_indices("{{") {
        if let Some(region) = simplified_schema::expression::scan::expression_region_at(text, start + 2, excluded)
            && region.start == start && (region.end.is_none() || !scan.expressions.iter().any(|span| span.start == start)) {
            return Err(located("expression/malformed", title, start, TemplateReason::InvalidExpression, None, "unclosed or empty template expression"));
        }
    }
    if let Some(token) = scan.tokens.first() {
        return Err(located("expression/not-allowed", title, token.start, TemplateReason::UnsafeSubstitution, None,
            "active literal tokens are forbidden in event templates"));
    }
    let mut spans = Vec::new();
    for location in scan.expressions {
        let expr = simplified_schema::expression::parse(&location.expression)
            .map_err(|e| located("expression/malformed", title, location.start, TemplateReason::InvalidExpression, None, e))?;
        admit(&expr, scope, true, reads).map_err(|error| at(error, title, location.start))?;
        spans.push((location.start, location.end, Some(expr), String::new()));
    }
    for literal in scan.literals { spans.push((literal.start, literal.end, None, format!("{{{{{}}}}}", literal.content))); }
    spans.sort_by_key(|row| row.0);
    let mut output = text.to_string();
    let mut slots = Vec::new();
    let mut salt = 0;
    while text.contains(&format!("DMEVENTSLOT{salt}X")) { salt += 1; }
    for (index, (start, end, expression, literal)) in spans.into_iter().enumerate().rev() {
        let marker = format!("DMEVENTSLOT{salt}X{index}END");
        output.replace_range(start..end, &marker);
        let intrinsic = expression.as_ref().is_some_and(uses_intrinsic);
        slots.push(Slot { marker, expression, literal, intrinsic });
    }
    Ok((output, slots))
}

fn at(mut error: TemplateError, title: bool, offset: usize) -> TemplateError {
    error.offset = offset;
    error.path = if title { "title" } else { "body" }.into();
    error
}

fn located(code: &str, title: bool, offset: usize, reason: TemplateReason, subject: Option<String>, message: impl ToString) -> TemplateError {
    at(TemplateError::typed(code, "body", reason, subject, message), title, offset)
}

fn refuse(code: &str, reason: TemplateReason, subject: impl Into<Option<String>>, message: impl ToString) -> TemplateError {
    TemplateError::typed(code, "body", reason, subject.into(), message)
}

/// Admit `expr` where `scope` holds. `formats` says whether its value can
/// reach output (a substitution, a string operand, a call argument) rather
/// than only a truth test or comparison.
pub(super) fn admit(expr: &Expr, scope: &Scope<'_>, formats: bool, reads: &mut Vec<String>) -> Result<(), TemplateError> {
    if let Some((root, steps)) = chain(expr) {
        return admit_read(&root, &steps, scope, formats, reads);
    }
    match expr {
        Expr::FunctionCall { name, args } => {
            if name.eq_ignore_ascii_case(TEMPLATE_VALUE) { return admit_intrinsic(args); }
            admit_function(name, args.len())?;
            let printed = !functions::reveals_only_argument_shape(name);
            for argument in args { admit(argument, scope, printed, reads)?; }
        }
        Expr::CallbackCall { name, args } => {
            if name.eq_ignore_ascii_case(TEMPLATE_VALUE) {
                return Err(refuse("expression/arguments/invalid-value", TemplateReason::InvalidArguments, TEMPLATE_VALUE.to_string(),
                    "template_value takes exactly err.location"));
            }
            admit_function(name, args.len())?;
            // `filter` returns the items themselves; `map` returns only what
            // its callback computes, which is admitted below.
            let printed = !name.eq_ignore_ascii_case("map") && formats;
            let mut element: Option<Option<Vec<Seg>>> = None;
            for argument in args {
                match argument {
                    CallArgument::Value(value) => {
                        admit(value, scope, printed || element.is_some(), reads)?;
                        if element.is_none() { element = Some(source_path(value, scope)); }
                    }
                    CallArgument::Callback(callback) => {
                        let item = element.clone().flatten().map(|mut path| { path.push(Seg::Index(0)); path });
                        let mut inner = scope.clone();
                        match &callback.pattern {
                            BindingPattern::Identifier(name) => inner.locals.push((name.clone(), item)),
                            BindingPattern::Fields(fields) => for field in fields {
                                let path = item.clone().map(|mut path| { path.push(Seg::Key(field.clone())); path });
                                inner.locals.push((field.clone(), path));
                            },
                        }
                        admit(&callback.body, &inner, true, reads)?;
                    }
                }
            }
        }
        Expr::Index { base, index } => {
            admit(base, scope, true, reads)?;
            admit(index, scope, true, reads)?;
        }
        Expr::MemberAccess { base, .. } | Expr::Paren(base) => admit(base, scope, true, reads)?,
        Expr::UnaryNot(value) | Expr::UnaryMinus(value) => admit(value, scope, false, reads)?,
        Expr::Comparison { left, right, .. } => {
            admit(left, scope, false, reads)?;
            admit(right, scope, false, reads)?;
        }
        Expr::Binary { left, right, .. } => {
            admit(left, scope, true, reads)?;
            admit(right, scope, true, reads)?;
        }
        Expr::LogicalOr { left, right } => {
            admit(left, scope, formats, reads)?;
            admit(right, scope, formats, reads)?;
        }
        Expr::Ternary { condition, then_branch, else_branch } => {
            admit(condition, scope, false, reads)?;
            admit(then_branch, &scope.with_cause(proven_cause(condition)), formats, reads)?;
            admit(else_branch, scope, formats, reads)?;
        }
        Expr::ArrayLiteral(items) => for value in items { admit(value, scope, true, reads)?; },
        Expr::ObjectLiteral(entries) => for entry in entries { admit(entry.value(), scope, true, reads)?; },
        Expr::Variable(_) | Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => {}
    }
    Ok(())
}

/// One authored access step.
enum Step<'e> {
    Key { name: String, bracket: bool },
    Index(usize),
    Computed(&'e Expr),
}

/// The variable root and steps of a pure read chain, or `None` when the
/// innermost base is not a variable.
fn chain(expr: &Expr) -> Option<(String, Vec<Step<'_>>)> {
    match expr {
        Expr::Variable(name) => {
            let mut parts = name.split('.');
            let root = parts.next()?.to_string();
            Some((root, parts.map(|part| Step::Key { name: part.into(), bracket: false }).collect()))
        }
        Expr::Paren(base) => chain(base),
        Expr::MemberAccess { base, name } => {
            let (root, mut steps) = chain(base)?;
            steps.extend(name.split('.').map(|part| Step::Key { name: part.into(), bracket: false }));
            Some((root, steps))
        }
        Expr::Index { base, index } => {
            let (root, mut steps) = chain(base)?;
            steps.push(match index.as_ref() {
                Expr::StringLiteral(key) => Step::Key { name: key.clone(), bracket: true },
                Expr::NumberLiteral(number) => match exact_index(*number) {
                    Some(position) => Step::Index(position),
                    None => Step::Computed(index),
                },
                other => Step::Computed(other),
            });
            Some((root, steps))
        }
        _ => None,
    }
}

/// A nonnegative integral literal that fits `usize` exactly.
pub(super) fn exact_index(number: f64) -> Option<usize> {
    (number.fract() == 0.0 && (0.0..9_007_199_254_740_992.0).contains(&number)).then_some(number as usize)
}

/// The record objects outside `detail` that print a line and column when
/// printed whole. Inside `detail`, the declaration decides ([`holds_position`]).
const WHOLE_COORDINATE_OBJECTS: &[&str] = &[
    "err", "err.location", "err.related", "err.related[]", "err.trail", "err.trail[]",
    "err.cause", "err.cause.location", "err.cause.related", "err.cause.related[]", "err.cause.trail", "err.cause.trail[]",
];

fn admit_read(root: &str, steps: &[Step<'_>], scope: &Scope<'_>, formats: bool, reads: &mut Vec<String>) -> Result<(), TemplateError> {
    for step in steps {
        if let Step::Computed(index) = step {
            admit(index, scope, true, reads)?;
            return Err(refuse("expression/unknown", TemplateReason::UndeclaredMember, None,
                "lookup indexes must be constant integer positions or string keys, so the member read is provably declared"));
        }
    }
    if root == "null" && steps.is_empty() { return Ok(()); }
    let base = if let Some((_, path)) = scope.locals.iter().rev().find(|(name, _)| name == root) {
        match path { Some(path) => path.clone(), None => return Ok(()) }
    } else if root == "err" {
        Vec::new()
    } else if root == "i" && let Some(item) = &scope.item {
        item.clone()
    } else {
        return Err(refuse("expression/unknown", TemplateReason::UnknownRoot, root.to_string(),
            format!("root '{root}' is unavailable to event templates; read facts through `err`")));
    };
    let mut full = base;
    let mut brackets = Vec::new();
    for step in steps {
        match step {
            Step::Key { name, bracket } => {
                if *bracket { brackets.push((full.len(), false)); }
                full.push(Seg::Key(name.clone()));
            }
            Step::Index(position) => { brackets.push((full.len(), true)); full.push(Seg::Index(*position)); }
            Step::Computed(_) => unreachable!("refused above"),
        }
    }
    let normalized = render(&full, true);
    let in_detail = |prefix: &str| normalized == prefix || normalized.starts_with(&format!("{prefix}.")) || normalized.starts_with(&format!("{prefix}["));
    let detail_read = in_detail("err.detail");
    let cause_detail = in_detail("err.cause.detail");
    let cause_schema = if cause_detail && full.len() > 2 { scope.cause.as_deref().and_then(cause_detail_schema) } else { None };
    if let Some(Seg::Key(key)) = full.last() {
        let parent = &full[..full.len() - 1];
        let coordinate = if detail_read {
            is_coordinate(scope.shape, &render(parent, false), key)
        } else if cause_detail {
            cause_schema.as_ref().is_some_and(|schema| is_coordinate(schema, &render(&parent[2..], false), key))
        } else {
            key == "line" || key == "column"
        };
        if coordinate {
            return Err(refuse("expression/not-allowed", TemplateReason::CoordinateRead, normalized.clone(),
                "a template never reads a source line or column; name the file, and place an authored site with `::code`"));
        }
    }
    let whole_position = formats && if detail_read {
        query(scope.shape, &full).is_some_and(|definition| holds_position(definition.def()))
    } else if let Some(schema) = &cause_schema {
        schema.query(&render(&full[2..], false)).ok().flatten().is_some_and(|definition| holds_position(definition.def()))
    } else {
        WHOLE_COORDINATE_OBJECTS.contains(&normalized.as_str())
    };
    if whole_position {
        return Err(refuse("expression/not-allowed", TemplateReason::CoordinateRead, normalized.clone(),
            "printing this whole object would print its line and column; read a member such as `file` instead"));
    }
    if cause_detail && full.len() > 2 {
        let rest = render(&full[2..], false);
        let declared = cause_schema.as_ref()
            .is_some_and(|schema| schema.query(&rest).ok().flatten().is_some());
        if !declared {
            return Err(refuse("expression/unknown", TemplateReason::UndeclaredMember, normalized,
                "a cause's detail is typed only where a condition proves its exact code, such as `err.cause.code == 'internal/bug'`"));
        }
        return Ok(());
    }
    if full.is_empty() { return Ok(()); }
    for (position, numeric) in brackets {
        let base_type = query(scope.shape, &full[..position]).ok_or_else(|| undeclared(&full[..position]))?;
        if !can_index(base_type.def(), numeric) {
            return Err(refuse("expression/unknown", TemplateReason::UndeclaredMember, render(&full[..=position], true),
                "index does not match the declared event field type"));
        }
    }
    if query(scope.shape, &full).is_none() { return Err(undeclared(&full)); }
    if detail_read {
        reads.push(normalized.trim_start_matches("err.detail").trim_start_matches('.').to_string());
    }
    Ok(())
}

fn is_number(definition: &PropertyDef) -> bool {
    let number = |value: &PropertyAtom| !value.is_array && matches!(value.ty, TypeExpr::Primitive(SimplifiedType::Number | SimplifiedType::NumberLike));
    match definition {
        PropertyDef::Single(value) => number(value),
        PropertyDef::Union(arms) => arms.iter().any(number),
    }
}

/// Whether `name`, among the `members` one object declares, is a source
/// coordinate: a number named `line`, `line_number`, or `*_line`, or a number
/// named `column` or `*_column` declared beside one. The declaration decides,
/// never the name alone: a `column` on an object with no line (a CSV column
/// ordinal), a count such as `lines`, a byte offset, and a text `native_line`
/// are ordinary facts.
fn coordinate_among<'d>(members: impl Iterator<Item = (&'d str, &'d PropertyDef)> + Clone, name: &str) -> bool {
    let line = |member: &str| member == "line" || member == "line_number" || member.ends_with("_line");
    let numeric = |wanted: &dyn Fn(&str) -> bool| members.clone().any(|(member, definition)| wanted(member) && is_number(definition));
    if line(name) { return numeric(&|member| member == name); }
    (name == "column" || name.ends_with("_column")) && numeric(&|member| member == name) && numeric(&line)
}

fn shape_members(shape: &SchemaShape) -> impl Iterator<Item = (&str, &PropertyDef)> + Clone {
    shape.properties.iter().map(|(name, definition)| (name.as_str(), definition))
}

fn inline_objects(definition: &PropertyDef) -> Vec<&SchemaShape> {
    fn atom<'d>(value: &'d PropertyAtom, out: &mut Vec<&'d SchemaShape>) {
        match &value.ty {
            TypeExpr::InlineObject(shape) => out.push(shape),
            TypeExpr::Union(arms) => for arm in arms { atom(arm, out); },
            _ => {}
        }
    }
    let mut out = Vec::new();
    match definition {
        PropertyDef::Single(value) => atom(value, &mut out),
        PropertyDef::Union(arms) => for arm in arms { atom(arm, &mut out); },
    }
    out
}

/// Whether the member `name` of the object (or list item) declared at
/// `parent` is a source coordinate ([`coordinate_among`]); an empty `parent`
/// is the root of `schema`.
pub(super) fn is_coordinate(schema: &SimplifiedSchema, parent: &str, name: &str) -> bool {
    if parent.is_empty() {
        let root = schema.properties();
        return coordinate_among(root.iter().map(|(member, definition)| (*member, definition.def())), name);
    }
    schema.query(parent).ok().flatten()
        .is_some_and(|definition| inline_objects(definition.def()).into_iter().any(|shape| coordinate_among(shape_members(shape), name)))
}

/// Whether printing a value of this declaration prints a source coordinate
/// it declares or contains.
fn holds_position(definition: &PropertyDef) -> bool {
    inline_objects(definition).into_iter().any(|shape| {
        shape.properties.keys().any(|name| coordinate_among(shape_members(shape), name)) || shape.properties.values().any(holds_position)
    })
}

fn undeclared(path: &[Seg]) -> TemplateError {
    let path = render(path, false);
    refuse("expression/unknown", TemplateReason::UndeclaredMember, format!("err.{path}"), format!("unknown event field 'err.{path}'"))
}

/// A path below `err`: `normalized` writes every index as `[]` and every key
/// as a dotted member, the form usage accounting compares; otherwise indexes
/// keep their position and keys that are not identifiers are quoted, the
/// form schema queries accept. The normalized form keeps the `err` root.
pub(super) fn render(path: &[Seg], normalized: bool) -> String {
    let mut out = if normalized { String::from("err") } else { String::new() };
    for seg in path {
        match seg {
            Seg::Index(position) => if normalized { out.push_str("[]") } else { out.push_str(&format!("[{position}]")) },
            Seg::Key(key) => {
                let identifier = !key.is_empty() && key.chars().all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-');
                if normalized || identifier {
                    if !out.is_empty() { out.push('.'); }
                    out.push_str(key);
                } else {
                    out.push_str(&format!("[{}]", serde_json::to_string(key).expect("string key")));
                }
            }
        }
    }
    out
}

fn query<'a>(shape: &'a SimplifiedSchema, path: &[Seg]) -> Option<simplified_schema::TypeDefinition<'a>> {
    shape.query(&render(path, false)).ok().flatten()
}

/// The declared path a value expression reads, when it is a plain read.
fn source_path(expr: &Expr, scope: &Scope<'_>) -> Option<Vec<Seg>> {
    let (root, steps) = chain(expr)?;
    let mut path = if let Some((_, path)) = scope.locals.iter().rev().find(|(name, _)| *name == root) {
        path.clone()?
    } else if root == "err" {
        Vec::new()
    } else if root == "i" {
        scope.item.clone()?
    } else {
        return None;
    };
    for step in steps {
        match step {
            Step::Key { name, .. } => path.push(Seg::Key(name)),
            Step::Index(position) => path.push(Seg::Index(position)),
            Step::Computed(_) => return None,
        }
    }
    Some(path)
}

/// The cause code `condition` proves when it holds: an exact comparison of
/// `err.cause.code` with a string literal, in parentheses or as an `and`
/// operand.
pub(super) fn proven_cause(condition: &Expr) -> Option<String> {
    match condition {
        Expr::Paren(inner) => proven_cause(inner),
        Expr::Comparison { left, op: ComparisonOp::Equal, right } => match (left.as_ref(), right.as_ref()) {
            (Expr::Variable(path), Expr::StringLiteral(code)) | (Expr::StringLiteral(code), Expr::Variable(path)) if path == "err.cause.code" => Some(code.clone()),
            _ => None,
        },
        Expr::FunctionCall { name, args } if name.eq_ignore_ascii_case("and") => args.iter().find_map(proven_cause),
        _ => None,
    }
}

/// The detail declaration of the embedded template `code` selects; only that
/// template is read, never the whole catalog.
fn cause_detail_schema(code: &str) -> Option<SimplifiedSchema> {
    let code: crate::user_events::Classification = code.parse().ok()?;
    let (_, source) = crate::user_events::embedded_templates::EMBEDDED_TEMPLATES.iter()
        .filter(|(prefix, _)| prefix.parse::<crate::user_events::ClassificationPrefix>().is_ok_and(|prefix| prefix.matches(code)))
        .max_by_key(|(prefix, _)| prefix.len())?;
    let (frontmatter, _) = super::schema::frontmatter(source).ok()?;
    let detail = super::schema::required_map(&frontmatter, "$schema").ok()?.get("detail")?;
    crate::note_work!(UserEventDetailPreparation);
    super::schema::compile(detail, "$schema.detail").ok()
}

fn admit_intrinsic(args: &[Expr]) -> Result<(), TemplateError> {
    let subject = || Some(TEMPLATE_VALUE.to_string());
    match args {
        [Expr::Variable(path)] if path == "err.location" => Ok(()),
        [] => Err(refuse("expression/arguments/missing", TemplateReason::InvalidArguments, subject(), "template_value takes exactly err.location")),
        [_] => Err(refuse("expression/arguments/invalid-value", TemplateReason::InvalidArguments, subject(), "template_value takes exactly err.location")),
        _ => Err(refuse("expression/arguments/too-many", TemplateReason::InvalidArguments, subject(), "template_value takes exactly err.location")),
    }
}

fn admit_function(name: &str, arity: usize) -> Result<(), TemplateError> {
    let lower = name.to_ascii_lowercase();
    match functions::builtin_slot_class(&lower) {
        None => Err(refuse("expression/not-allowed", TemplateReason::HostCall, lower.clone(),
            format!("`{lower}` is not a built-in function; event templates call only pure built-ins"))),
        Some(SlotClass::Pure) => {
            if let Some(registration) = functions::function_registration(&lower)
                && let Err(error) = registration.check_arity(arity) {
                return Err(binding_error(&error, "body"));
            }
            Ok(())
        }
        Some(_) => Err(refuse("expression/not-allowed", TemplateReason::EffectfulCall, lower.clone(),
            format!("`{lower}` reads or acts; event templates call only pure built-ins"))),
    }
}

/// A pure call that does not bind, classified as an ordinary call is.
pub(super) fn binding_error(error: &CallBindingError, path: &str) -> TemplateError {
    let code = match error {
        CallBindingError::Type { .. } => "expression/arguments/invalid-type",
        CallBindingError::Arity { supplied, candidates, .. } => {
            if candidates.iter().any(|candidate| matches!(candidate.problem, SignatureProblem::Arity { min, .. } if *supplied < min)) {
                "expression/arguments/missing"
            } else {
                "expression/arguments/too-many"
            }
        }
        CallBindingError::AmbiguousOverload { .. } => "expression/arguments/ambiguous",
        CallBindingError::ImplementationContract(_) => "internal/bug",
    };
    TemplateError::typed(code, path, TemplateReason::InvalidArguments, Some(error.function().to_string()), error)
}

/// Whether `expr` calls the `template_value` intrinsic anywhere.
pub(super) fn uses_intrinsic(expr: &Expr) -> bool {
    let mut found = false;
    visit(expr, &mut |node| if let Expr::FunctionCall { name, .. } = node && name.eq_ignore_ascii_case(TEMPLATE_VALUE) { found = true; });
    found
}

/// `expr` with every `template_value(err.location)` replaced by `quoted`
/// as a string literal, so the captured text is data and never evaluated.
pub(super) fn lower_intrinsic(expr: &Expr, quoted: &str) -> Expr {
    let lower = |value: &Expr| Box::new(lower_intrinsic(value, quoted));
    match expr {
        Expr::FunctionCall { name, .. } if name.eq_ignore_ascii_case(TEMPLATE_VALUE) => Expr::StringLiteral(quoted.to_string()),
        Expr::FunctionCall { name, args } => Expr::FunctionCall { name: name.clone(), args: args.iter().map(|value| lower_intrinsic(value, quoted)).collect() },
        Expr::CallbackCall { name, args } => Expr::CallbackCall { name: name.clone(), args: args.iter().map(|argument| match argument {
            CallArgument::Value(value) => CallArgument::Value(lower_intrinsic(value, quoted)),
            CallArgument::Callback(callback) => {
                let mut callback = callback.clone();
                callback.body = lower_intrinsic(&callback.body, quoted);
                CallArgument::Callback(callback)
            }
        }).collect() },
        Expr::UnaryNot(value) => Expr::UnaryNot(lower(value)),
        Expr::UnaryMinus(value) => Expr::UnaryMinus(lower(value)),
        Expr::Paren(value) => Expr::Paren(lower(value)),
        Expr::Binary { op, left, right } => Expr::Binary { op: *op, left: lower(left), right: lower(right) },
        Expr::Comparison { left, op, right } => Expr::Comparison { left: lower(left), op: *op, right: lower(right) },
        Expr::LogicalOr { left, right } => Expr::LogicalOr { left: lower(left), right: lower(right) },
        Expr::Index { base, index } => Expr::Index { base: lower(base), index: lower(index) },
        Expr::MemberAccess { base, name } => Expr::MemberAccess { base: lower(base), name: name.clone() },
        Expr::Ternary { condition, then_branch, else_branch } => Expr::Ternary { condition: lower(condition), then_branch: lower(then_branch), else_branch: lower(else_branch) },
        Expr::ArrayLiteral(items) => Expr::ArrayLiteral(items.iter().map(|value| lower_intrinsic(value, quoted)).collect()),
        Expr::ObjectLiteral(entries) => {
            let mut entries = entries.clone();
            for entry in &mut entries {
                match entry {
                    ObjectEntry::Field { value, .. } => *value = lower_intrinsic(value, quoted),
                    ObjectEntry::Spread { operand } => *operand = lower_intrinsic(operand, quoted),
                }
            }
            Expr::ObjectLiteral(entries)
        }
        Expr::Variable(_) | Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => expr.clone(),
    }
}

fn visit(expr: &Expr, f: &mut impl FnMut(&Expr)) {
    f(expr);
    match expr {
        Expr::FunctionCall { args, .. } => for value in args { visit(value, f); },
        Expr::CallbackCall { args, .. } => for argument in args {
            match argument { CallArgument::Value(value) => visit(value, f), CallArgument::Callback(callback) => visit(&callback.body, f) }
        },
        Expr::UnaryNot(value) | Expr::UnaryMinus(value) | Expr::Paren(value) | Expr::MemberAccess { base: value, .. } => visit(value, f),
        Expr::Binary { left, right, .. } | Expr::Comparison { left, right, .. } | Expr::LogicalOr { left, right }
        | Expr::Index { base: left, index: right } => { visit(left, f); visit(right, f); }
        Expr::Ternary { condition, then_branch, else_branch } => { visit(condition, f); visit(then_branch, f); visit(else_branch, f); }
        Expr::ArrayLiteral(items) => for value in items { visit(value, f); },
        Expr::ObjectLiteral(entries) => for entry in entries { visit(entry.value(), f); },
        Expr::Variable(_) | Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => {}
    }
}

/// Whether a declared array (or tuple) admits a numeric index, and an
/// object a string key.
pub(super) fn can_index(definition: &simplified_schema::PropertyDef, numeric: bool) -> bool {
    fn atom(value: &simplified_schema::PropertyAtom, numeric: bool) -> bool {
        if numeric && value.is_array { return true; }
        if value.is_array { return false; }
        match &value.ty {
            simplified_schema::TypeExpr::Tuple(_) => numeric,
            simplified_schema::TypeExpr::InlineObject(_) => !numeric,
            simplified_schema::TypeExpr::Union(arms) => arms.iter().any(|value| atom(value, numeric)),
            _ => false,
        }
    }
    match definition {
        simplified_schema::PropertyDef::Single(value) => atom(value, numeric),
        simplified_schema::PropertyDef::Union(arms) => arms.iter().any(|value| atom(value, numeric)),
    }
}

/// The declared array at `path`, for a `::map` source.
pub(super) fn is_declared_array(shape: &SimplifiedSchema, path: &[Seg]) -> bool {
    query(shape, path).is_some_and(|definition| can_index(definition.def(), true))
}

/// Every marker must sit in text or inline code, and nothing may become
/// HTML, an embedded tree marker, or an executable fence.
pub(super) fn check_positions(node: &RenderNode, markers: &[&str]) -> Result<(), TemplateError> {
    let mut seen = HashSet::new();
    fn walk<'m>(node: &RenderNode, markers: &[&'m str], seen: &mut HashSet<&'m str>) -> Result<(), TemplateError> {
        match &node.kind {
            NodeKind::Html { .. } | NodeKind::Extended { .. } => return Err(refuse("expression/not-allowed", TemplateReason::UnsafeSubstitution, None,
                "HTML and embedded render-tree markers are forbidden in event templates")),
            NodeKind::Code { lang, meta, .. } => {
                let info = format!("{} {}", lang.as_deref().unwrap_or(""), meta.as_deref().unwrap_or(""));
                if info.contains("{{") || meta.as_ref().is_some_and(|meta| !meta.trim().is_empty()) {
                    return Err(refuse("expression/not-allowed", TemplateReason::UnsafeSubstitution, None,
                        "executable fence metadata and fence slots are forbidden"));
                }
            }
            NodeKind::Text { value } | NodeKind::InlineCode { value } => for marker in markers {
                if value.contains(marker) { seen.insert(*marker); }
            },
            _ => {}
        }
        if let NodeKind::Section { heading, .. } = &node.kind { for child in heading { walk(child, markers, seen)?; } }
        for child in node.children() { walk(child, markers, seen)?; }
        Ok(())
    }
    walk(node, markers, &mut seen)?;
    if markers.iter().any(|marker| !seen.contains(marker)) {
        return Err(refuse("expression/not-allowed", TemplateReason::UnsafeSubstitution, None,
            "substitutions are permitted only in text and inline code"));
    }
    Ok(())
}

/// Facts read through `i` resolve against the map item; everything else
/// against `err`.
pub(super) fn item_value<'v>(facts: &'v Value, item: Option<&'v Value>, path: &str) -> Option<&'v Value> {
    let mut keys = path.split('.');
    let mut value = match keys.next()? {
        "err" => facts,
        "i" => item?,
        _ => return None,
    };
    for key in keys { value = value.get(key)?; }
    Some(value)
}

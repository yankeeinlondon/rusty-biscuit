//! Passive admission and literal-safe evaluation of compiled user-event templates.

mod completion;
mod directives;
mod expressions;
mod schema;
mod usage;

use std::sync::{Arc, OnceLock};

use renderable::tree::{Document, NodeKind, RenderNode, SourceDescriptor};
use renderable::tree::render::markdown::{MarkdownRenderOptions, render_markdown_document};
use serde_json::Value;
use simplified_schema::{SchemaShape, SimplifiedSchema};

pub(super) use schema::locate;
pub use completion::{CODE_OPTIONS, DIRECTIVES, USAGE_CONSUMERS, admitted_functions};

use super::source::CapturedSources;
use super::{Classification, ClassificationPrefix, EventFacts, EventSeverity};
use crate::markdown::compose::expression::{EvaluationLookup, Expr, ExpressionError, FunctionDispatch, evaluate, is_truthy, scalar_string};
use crate::markdown::render_tree::fold_markdown_to_document;

/// A located refusal suitable for both authoring diagnostics and catalog checks.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{path}: {message}")]
#[allow(missing_docs)]
pub struct TemplateError {
    pub classification: Classification,
    pub path: String,
    pub message: String,
    pub offset: usize,
    /// Typed facts an author (or DMLS) distinguishes without reading `message`.
    pub problem: Option<TemplateProblem>,
}

impl TemplateError {
    pub(super) fn new(code: &str, path: &str, message: impl ToString) -> Self {
        Self { classification: code.parse().expect("registered template error"), path: path.into(), message: message.to_string(), offset: 0, problem: None }
    }
    pub(super) fn schema(path: &str, message: impl ToString) -> Self {
        Self::new("schema/malformed", path, message)
    }
    /// A refusal with its typed reason; `subject` is the member, consumer,
    /// directive, option, or function the reason concerns.
    pub(crate) fn typed(code: &str, path: &str, reason: TemplateReason, subject: Option<String>, message: impl ToString) -> Self {
        let mut error = Self::new(code, path, message);
        error.problem = Some(TemplateProblem { reason, subject });
        error
    }
}

/// Structured facts of a template refusal.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TemplateProblem {
    #[allow(missing_docs)]
    pub reason: TemplateReason,
    /// The declaration or read path, member, consumer, directive, option,
    /// or function the reason concerns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
}

/// Why a template was refused; serialized as a snake_case token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum TemplateReason {
    InvalidExpression,
    UnknownRoot,
    UndeclaredMember,
    EffectfulCall,
    HostCall,
    CoordinateRead,
    UnsafeSubstitution,
    InvalidArguments,
    UnknownDirective,
    ForbiddenDirective,
    NestedMap,
    MapCallback,
    InvalidTarget,
    UnknownOption,
    DuplicateOption,
    InvalidContext,
    InvalidSource,
    MissingCondition,
    Unclosed,
    Unopened,
    InvalidDetailUsageShape,
    InvalidConsumerType,
    UnknownUsagePath,
    UnknownConsumer,
    UnreadDetail,
    ReadUsageEntry,
    UnprovenUsageEntry,
    InheritedContractChanged,
}

impl TemplateReason {
    /// The snake_case token.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidExpression => "invalid_expression",
            Self::UnknownRoot => "unknown_root",
            Self::UndeclaredMember => "undeclared_member",
            Self::EffectfulCall => "effectful_call",
            Self::HostCall => "host_call",
            Self::CoordinateRead => "coordinate_read",
            Self::UnsafeSubstitution => "unsafe_substitution",
            Self::InvalidArguments => "invalid_arguments",
            Self::UnknownDirective => "unknown_directive",
            Self::ForbiddenDirective => "forbidden_directive",
            Self::NestedMap => "nested_map",
            Self::MapCallback => "map_callback",
            Self::InvalidTarget => "invalid_target",
            Self::UnknownOption => "unknown_option",
            Self::DuplicateOption => "duplicate_option",
            Self::InvalidContext => "invalid_context",
            Self::InvalidSource => "invalid_source",
            Self::MissingCondition => "missing_condition",
            Self::Unclosed => "unclosed",
            Self::Unopened => "unopened",
            Self::InvalidDetailUsageShape => "invalid_detail_usage_shape",
            Self::InvalidConsumerType => "invalid_consumer_type",
            Self::UnknownUsagePath => "unknown_usage_path",
            Self::UnknownConsumer => "unknown_consumer",
            Self::UnreadDetail => "unread_detail",
            Self::ReadUsageEntry => "read_usage_entry",
            Self::UnprovenUsageEntry => "unproven_usage_entry",
            Self::InheritedContractChanged => "inherited_contract_changed",
        }
    }
}

/// Who reads a declared fact the title and body do not print.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UsageConsumer {
    /// A lifecycle handler reading `err.detail.*`.
    Lifecycle,
    /// The machine report.
    Report,
}

/// The human presentation program beside a prepared message: evaluated
/// prose fragments in template order, with typed excerpt placements between
/// them. The machine `message` is the prose alone.
#[derive(Debug, Clone, Default)]
pub struct PresentationPlan {
    #[allow(missing_docs)]
    pub blocks: Vec<PlanBlock>,
}

/// One step of a [`PresentationPlan`].
#[derive(Debug, Clone)]
pub enum PlanBlock {
    /// Evaluated, literal-safe Markdown blocks.
    Prose(Vec<RenderNode>),
    /// A placed excerpt of a captured site, `context` lines around it.
    Excerpt {
        #[allow(missing_docs)]
        target: super::source::ExcerptTarget,
        #[allow(missing_docs)]
        context: usize,
    },
}

impl PresentationPlan {
    /// Whether any block places an excerpt.
    pub fn places_excerpt(&self) -> bool { self.blocks.iter().any(|block| matches!(block, PlanBlock::Excerpt { .. })) }
}

/// A message and the literal-safe tree from which its Markdown was lowered.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct PreparedMessage {
    pub title: String,
    pub message: String,
    pub document: Document,
    pub plan: PresentationPlan,
}

#[derive(Debug, Clone)]
pub(super) struct Slot {
    marker: String,
    expression: Option<Expr>,
    literal: String,
    /// Whether `expression` calls `template_value`, lowered before evaluation.
    intrinsic: bool,
}

/// A checked declaration whose preparation never evaluates an expression.
#[derive(Debug, Clone)]
pub struct PreparedTemplate {
    severity: EventSeverity,
    title: String,
    body: String,
    detail: Arc<DetailDeclaration>,
    facts_schema: Arc<SimplifiedSchema>,
    facts_shape: Arc<SchemaShape>,
    example: Value,
    /// Absent and `{}` are distinct: absence justifies nothing, an empty map
    /// is an explicit empty set.
    detail_usage: Option<std::collections::BTreeMap<String, UsageConsumer>>,
    title_slots: Vec<Slot>,
    program: Vec<directives::Node>,
    /// Absent from the body and title, so instance markers cannot collide
    /// with authored text.
    instance_salt: usize,
}

/// A template's closed `$schema.detail` declaration and its compiled schema,
/// read from the frontmatter alone: no facts schema, example, title, or body
/// is prepared, and none of them is judged. A reader that needs only the
/// names and types a code's detail declares takes this; whether the template
/// is valid as a whole is [`PreparedTemplate`]'s to say.
#[derive(Debug)]
pub struct DetailDeclaration {
    prefix: String,
    detail: Value,
    field_names: Vec<String>,
    schema: SimplifiedSchema,
    /// Filled by the first full preparation of the template. A refusal is
    /// kept without its source location.
    facts: OnceLock<Result<PreparedFacts, TemplateError>>,
}

#[derive(Debug, Clone)]
struct PreparedFacts {
    schema: Arc<SimplifiedSchema>,
    shape: Arc<SchemaShape>,
}

#[allow(missing_docs)]
impl DetailDeclaration {
    /// Read the declaration of the template at `prefix` from supplied text.
    pub fn parse(prefix: &str, source: &str) -> Result<Self, TemplateError> {
        Self::parse_unlocated(prefix, source).map_err(|error| schema::locate(error, source))
    }

    pub(super) fn parse_unlocated(prefix: &str, source: &str) -> Result<Self, TemplateError> {
        let (frontmatter, _) = schema::frontmatter(source)?;
        Self::of_frontmatter(prefix, &frontmatter)
    }

    fn of_frontmatter(prefix: &str, frontmatter: &serde_json::Map<String, Value>) -> Result<Self, TemplateError> {
        crate::note_work!(UserEventDetailPreparation);
        let declaration = schema::required_map(frontmatter, "$schema")?;
        if declaration.len() != 1 || !declaration.contains_key("detail") {
            return Err(TemplateError::schema("$schema", "declare only the closed inline detail object"));
        }
        let detail = declaration["detail"].clone();
        schema::check_detail(&detail, "$schema.detail")?;
        let schema = schema::compile(&detail, "$schema.detail")?;
        let field_names = detail.as_object().expect("closed detail object").keys()
            .filter(|name| !name.starts_with('$')).cloned().collect();
        Ok(Self { prefix: prefix.into(), detail, field_names, schema, facts: OnceLock::new() })
    }

    fn facts(&self) -> Result<PreparedFacts, TemplateError> {
        self.facts.get_or_init(|| {
            let (schema, shape) = schema::facts_schema(&self.detail)?;
            Ok(PreparedFacts { schema: Arc::new(schema), shape: Arc::new(shape) })
        }).clone()
    }

    /// The template the declaration was read from: for an inherited code,
    /// the ancestor that declares it.
    pub fn prefix(&self) -> &str { &self.prefix }
    pub fn declaration(&self) -> &Value { &self.detail }
    /// The declared fields in authored order, without `$` metadata keys.
    pub fn field_names(&self) -> &[String] { &self.field_names }
    pub fn schema(&self) -> &SimplifiedSchema { &self.schema }
}

#[allow(missing_docs)]
impl PreparedTemplate {
    /// Parse and check every expression, including branches that would not run.
    pub fn parse(prefix: &str, source: &str) -> Result<Self, TemplateError> {
        let prepared = Self::parse_with_cause_severity(prefix, source, None)?;
        schema::validate_embedded_cause_detail(prepared.example()).map_err(|error| schema::locate(error, source))?;
        Ok(prepared)
    }

    pub(crate) fn parse_with_cause_severity(prefix: &str, source: &str, cause_severity: Option<EventSeverity>) -> Result<Self, TemplateError> {
        Self::parse_unlocated(prefix, source, cause_severity, own_detail(prefix)).map_err(|error| schema::locate(error, source))
    }

    /// Prepare an embedded template over its shared `detail` entry, so the
    /// declaration is not read again.
    pub(super) fn parse_embedded(source: &str, detail: &Arc<DetailDeclaration>, cause_severity: Option<EventSeverity>) -> Result<Self, TemplateError> {
        Self::parse_unlocated(detail.prefix(), source, cause_severity, |_| Ok(detail.clone())).map_err(|error| schema::locate(error, source))
    }

    fn parse_unlocated(prefix: &str, source: &str, cause_severity: Option<EventSeverity>,
        detail: impl FnOnce(&serde_json::Map<String, Value>) -> Result<Arc<DetailDeclaration>, TemplateError>) -> Result<Self, TemplateError> {
        let mut prepared = Self::declaration_unlocated(prefix, source, cause_severity, detail)?;
        let scope = expressions::Scope::new(&prepared.facts_schema);
        let mut reads = Vec::new();
        let (title, title_slots) = expressions::prepare(&prepared.title, &scope, true, &mut reads)?;
        let program = directives::compile(&prepared.body, &scope, &mut reads)?;
        let leaves = usage::declared_leaves(prepared.detail_declaration())?;
        usage::account(prefix, &leaves, &reads, prepared.detail_usage.as_ref())?;
        let mut instance_salt = 0;
        while source.contains(&format!("DMEVENTVALUE{instance_salt}X")) { instance_salt += 1; }
        prepared.title = title;
        prepared.title_slots = title_slots;
        prepared.program = program;
        prepared.instance_salt = instance_salt;
        Ok(prepared)
    }

    /// Prepare the facts declaration while an editor may hold incomplete body text.
    pub fn parse_declaration(prefix: &str, source: &str) -> Result<Self, TemplateError> {
        let prepared = Self::declaration_unlocated(prefix, source, None, own_detail(prefix)).map_err(|error| schema::locate(error, source))?;
        schema::validate_embedded_cause_detail(prepared.example()).map_err(|error| schema::locate(error, source))?;
        Ok(prepared)
    }

    fn declaration_unlocated(prefix: &str, source: &str, cause_severity: Option<EventSeverity>,
        detail: impl FnOnce(&serde_json::Map<String, Value>) -> Result<Arc<DetailDeclaration>, TemplateError>) -> Result<Self, TemplateError> {
        crate::note_work!(UserEventFullPreparation);
        let _: ClassificationPrefix = prefix.parse().map_err(|e| TemplateError::schema("code", e))?;
        let (frontmatter, body) = schema::frontmatter(source)?;
        for key in frontmatter.keys() {
            if !matches!(key.as_str(), "title" | "severity" | "$schema" | "example" | "detail-usage") {
                return Err(TemplateError::schema(key, "unknown template field"));
            }
        }
        let title = schema::required_text(&frontmatter, "title")?.to_string();
        if title.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')) {
            return Err(TemplateError::schema("title", "title must be single-line plain text"));
        }
        let severity = match schema::required_text(&frontmatter, "severity")? {
            "error" => EventSeverity::Error, "warn" => EventSeverity::Warn,
            "info" => EventSeverity::Info, "debug" => EventSeverity::Debug,
            _ => return Err(TemplateError::schema("severity", "expected error, warn, info, or debug")),
        };
        let detail = detail(&frontmatter)?;
        let PreparedFacts { schema: facts_schema, shape: facts_shape } = detail.facts()?;
        let mut example = Value::Object(schema::required_map(&frontmatter, "example")?.clone());
        let cause_severity = if let Some(severity) = cause_severity { Some(severity) }
            else { schema::cause_severity(&example)? };
        schema::normalize_example(&mut example, "example", severity, cause_severity)?;
        let code: Classification = example["code"].as_str().expect("normalized code").parse()
            .map_err(|e| TemplateError::schema("example.code", e))?;
        if !prefix.parse::<ClassificationPrefix>().expect("checked prefix").matches(code) {
            return Err(TemplateError::schema("example.code", "example must select this template"));
        }
        let detail_usage = match frontmatter.get("detail-usage") {
            None => None,
            Some(value) => Some(schema::detail_usage(value)?),
        };
        let prepared = Self { severity, title, body, detail, facts_schema, facts_shape, example, detail_usage,
            title_slots: Vec::new(), program: Vec::new(), instance_salt: 0 };
        prepared.validate_facts(&prepared.example).map_err(|mut error| { error.path = if error.path.is_empty() { "example".into() } else { format!("example.{}", error.path) }; error })?;
        Ok(prepared)
    }

    pub fn prefix(&self) -> &str { self.detail.prefix() }
    pub fn severity(&self) -> EventSeverity { self.severity }
    pub fn detail_schema(&self) -> &SimplifiedSchema { self.detail.schema() }
    pub fn detail_declaration(&self) -> &Value { self.detail.declaration() }
    pub fn facts_schema(&self) -> &SimplifiedSchema { &self.facts_schema }
    pub fn facts_shape(&self) -> &SchemaShape { &self.facts_shape }
    /// The declared root a template expression reads: one required `err`
    /// object typed by [`Self::facts_shape`], and nothing else, so an editor
    /// types a template site without spelling the root itself.
    pub fn expression_root(&self) -> simplified_schema::SchemaRoot {
        let mut scope = SchemaShape::default();
        scope.properties.insert("err".to_string(), simplified_schema::PropertyDef::Single(simplified_schema::PropertyAtom {
            ty: simplified_schema::TypeExpr::InlineObject(self.facts_shape().clone()),
            is_array: false,
            constraints: vec![simplified_schema::Constraint::Required],
            array_constraints: Vec::new(),
            description: None,
        }));
        simplified_schema::SchemaRoot::Single(scope)
    }
    pub fn example(&self) -> &Value { &self.example }
    pub fn detail_usage(&self) -> Option<&std::collections::BTreeMap<String, UsageConsumer>> { self.detail_usage.as_ref() }

    pub fn validate_facts(&self, facts: &Value) -> Result<(), TemplateError> {
        schema::validate_identity(facts)?;
        let code: Classification = facts["code"].as_str().expect("validated code").parse().expect("validated classification");
        if !self.prefix().parse::<ClassificationPrefix>().expect("prepared prefix").matches(code) {
            return Err(TemplateError::schema("code", "facts do not select this template"));
        }
        self.facts_schema.validate_strict(facts).map_err(|e| schema::validation_error(e, ""))?;
        if facts.get("detail").is_none() { return Err(TemplateError::schema("detail", "detail is required")); }
        schema::validate_contract(facts, self.detail_schema())
    }

    pub fn check_inherits(&self, parent: &PreparedTemplate) -> Result<(), TemplateError> {
        for key in parent.detail.field_names() {
            let changed = |message: &str| TemplateError::typed("schema/conflict", &format!("$schema.detail.{key}"),
                TemplateReason::InheritedContractChanged, Some(key.clone()), message);
            let old = parent.detail_schema().query_steps(&[simplified_schema::completion::PathStep::Key(key)])
                .ok_or_else(|| changed("missing inherited field"))?;
            let new = self.detail_schema().query_steps(&[simplified_schema::completion::PathStep::Key(key)])
                .ok_or_else(|| changed("missing inherited field"))?;
            if schema::normalized_field(parent.detail_schema(), key)? != schema::normalized_field(self.detail_schema(), key)?
                || old.is_required() != new.is_required()
                || !simplified_schema::is_definition_subtype_with_definitions(new.def(), old.def(), new.definitions())
                || !simplified_schema::is_definition_subtype_with_definitions(old.def(), new.def(), old.definitions()) {
                return Err(changed("inherited type, constraints, and presence must be preserved"));
            }
        }
        Ok(())
    }

    pub fn render(&self, facts: &EventFacts) -> Result<PreparedMessage, TemplateError> {
        let mut value = serde_json::to_value(facts).map_err(|e| TemplateError::schema("", e))?;
        value["severity"] = serde_json::to_value(facts.severity_override.unwrap_or(self.severity)).map_err(|e| TemplateError::schema("severity", e))?;
        self.render_value(&value)
    }

    pub fn render_value(&self, facts: &Value) -> Result<PreparedMessage, TemplateError> {
        self.render_with_sources(facts, &CapturedSources::default())
    }

    /// Evaluate the title and body with `template_value(err.location)`
    /// quoting the primary site's captured authored value (`""` without one).
    pub fn render_with_sources(&self, facts: &Value, sources: &CapturedSources) -> Result<PreparedMessage, TemplateError> {
        self.validate_facts(facts)?;
        let mut prepared = self.evaluate(facts, sources)?;
        // Only the plan is drawn for a person; `message` is data. A value can
        // no longer be told from the template's words once it is prose, so the
        // body is evaluated again over the facts a person is shown.
        if let Some(shown) = self.shown_facts(facts) {
            prepared.plan = self.evaluate(&shown, sources)?.plan;
        }
        Ok(prepared)
    }

    /// `facts` as a person reads them, with no source coordinate in a parser's
    /// message or in a place this body prints; `None` when nothing changes.
    fn shown_facts(&self, facts: &Value) -> Option<Value> {
        let detail = facts.get("detail")?;
        let mut changes: Vec<(&str, Value)> = Vec::new();
        for key in ["parser_message", "parser_error"] {
            if let Some(written) = detail.get(key).and_then(Value::as_str)
                && let std::borrow::Cow::Owned(shown) = crate::findings::without_positions(written)
            {
                changes.push((key, shown.into()));
            }
        }
        if let Some(property) = detail.get("property").and_then(Value::as_str).and_then(without_body_line) {
            changes.push(("property", property.into()));
        }
        // Null, so the clause the template guards with `is_number()` is left out.
        let offset = self.body.contains("byte_offset") && detail.pointer("/data_location/byte_offset").is_some_and(Value::is_number);
        if changes.is_empty() && !offset {
            return None;
        }
        let mut shown = facts.clone();
        for (key, value) in changes { shown["detail"][key] = value; }
        if offset { shown["detail"]["data_location"]["byte_offset"] = Value::Null; }
        Some(shown)
    }

    fn evaluate(&self, facts: &Value, sources: &CapturedSources) -> Result<PreparedMessage, TemplateError> {
        let quoted = sources.primary.as_deref().and_then(super::source::CapturedSite::value_text).unwrap_or("");
        let lookup = FactsLookup { facts, item: None };
        let title = substitute(&self.title, &self.title_slots, &lookup, quoted, "title")?;
        if title.trim().is_empty() || title.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')) {
            return Err(TemplateError::schema("title", "evaluated title must be nonempty single-line text"));
        }
        let mut expansion = Expansion { salt: self.instance_salt, segments: Vec::new(), values: Vec::new() };
        expand(&self.program, &lookup, quoted, &mut expansion)?;
        let mut blocks = Vec::new();
        let mut prose: Vec<RenderNode> = Vec::new();
        let mut skeleton = None;
        for segment in expansion.segments {
            let document = match segment {
                Segment::Excerpt { target, context } => { blocks.push(PlanBlock::Excerpt { target, context }); continue; }
                Segment::Text { text, .. } if text.trim().is_empty() => continue,
                Segment::Text { single: Some((document, values)), .. } => {
                    let mut document = document.clone();
                    replace_node(&mut document.root, &values);
                    document
                }
                Segment::Text { text, single: None } => fold_filled(&text, &expansion.values)?,
            };
            let children = document.root.children().to_vec();
            prose.extend(children.iter().cloned());
            blocks.push(PlanBlock::Prose(children));
            skeleton.get_or_insert(document);
        }
        let mut document = match skeleton { Some(document) => document, None => fold_filled("", &[])? };
        if let Some(children) = document.root.children_mut() { *children = prose; }
        let message = render_markdown_document(&document, &MarkdownRenderOptions::default())
            .map_err(|e| TemplateError::schema("body", e))?.output;
        Ok(PreparedMessage { title, message, document, plan: PresentationPlan { blocks } })
    }
}

/// `body:12.when`, how a host names a place in the body, as `body.when`.
fn without_body_line(property: &str) -> Option<String> {
    let rest = property.strip_prefix("body:")?;
    let after = rest.trim_start_matches(|ch: char| ch.is_ascii_digit());
    (after.len() < rest.len() && (after.is_empty() || after.starts_with('.'))).then(|| format!("body{after}"))
}

/// Reads a caller-supplied template's own declaration, into an entry only that
/// template holds.
fn own_detail(prefix: &str) -> impl FnOnce(&serde_json::Map<String, Value>) -> Result<Arc<DetailDeclaration>, TemplateError> {
    move |frontmatter| DetailDeclaration::of_frontmatter(prefix, frontmatter).map(Arc::new)
}

/// Fold expanded Markdown and fill its instance markers with literal text.
fn fold_filled(text: &str, values: &[(String, String)]) -> Result<Document, TemplateError> {
    let (mut document, _) = fold_markdown_to_document(SourceDescriptor::Virtual { name: directives::FOLD_SOURCE.into() }, text);
    let markers = values.iter().map(|(marker, _)| marker.as_str()).filter(|marker| text.contains(marker)).collect::<Vec<_>>();
    expressions::check_positions(&document.root, &markers)?;
    replace_node(&mut document.root, values);
    Ok(document)
}

/// Body text with instance markers, interleaved with excerpt placements.
struct Expansion<'p> {
    salt: usize,
    segments: Vec<Segment<'p>>,
    values: Vec<(String, String)>,
}

enum Segment<'p> {
    /// Expanded Markdown with instance markers. `single` holds the fold of
    /// the one fragment this text came from, with its slot values, so the
    /// common template without blocks or maps is never folded again.
    Text { text: String, single: Option<(&'p Document, Vec<(String, String)>)> },
    Excerpt { target: super::source::ExcerptTarget, context: usize },
}

fn expand<'p>(nodes: &'p [directives::Node], lookup: &FactsLookup<'_>, quoted: &str, out: &mut Expansion<'p>) -> Result<(), TemplateError> {
    for node in nodes {
        match node {
            directives::Node::Fragment { text, slots, document } => {
                let mut renamed = Vec::with_capacity(slots.len());
                let mut filled = Vec::with_capacity(slots.len());
                for slot in slots {
                    let value = slot_value(slot, lookup, quoted, "body")?;
                    let marker = format!("DMEVENTVALUE{}X{}END", out.salt, out.values.len());
                    out.values.push((marker.clone(), value.clone()));
                    renamed.push((slot.marker.clone(), marker));
                    filled.push((slot.marker.clone(), value));
                }
                let expanded = replace_once(text, &renamed);
                match out.segments.last_mut() {
                    Some(Segment::Text { text, single }) => { text.push_str(&expanded); *single = None; }
                    _ => out.segments.push(Segment::Text { text: expanded, single: Some((document.as_ref(), filled)) }),
                }
            }
            directives::Node::Block { condition, children } => {
                let expr = if condition.intrinsic { std::borrow::Cow::Owned(expressions::lower_intrinsic(&condition.expr, quoted)) }
                    else { std::borrow::Cow::Borrowed(&condition.expr) };
                if is_truthy(&evaluate(&expr, lookup).map_err(|error| evaluation_error(error, "body"))?) {
                    expand(children, lookup, quoted, out)?;
                }
            }
            directives::Node::Map { source, children } => {
                let Some(items) = lookup.get(&format!("err.{source}")) else { continue };
                let Value::Array(items) = items else {
                    if items.is_null() { continue; }
                    return Err(TemplateError::schema("body", format!("`::map err.{source}` needs a list")));
                };
                for item in &items {
                    expand(children, &FactsLookup { facts: lookup.facts, item: Some(item) }, quoted, out)?;
                }
            }
            directives::Node::Excerpt { target, context } => out.segments.push(Segment::Excerpt { target: *target, context: *context }),
        }
    }
    Ok(())
}

/// The expression scope is `{err: facts}` (plus `i` inside a `::map`); the
/// record itself is never serialized with that wrapper. Only pure built-ins
/// are dispatched.
struct FactsLookup<'a> {
    facts: &'a Value,
    item: Option<&'a Value>,
}
impl EvaluationLookup for FactsLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        expressions::item_value(self.facts, self.item, path).cloned()
    }

    fn function_dispatch(&self) -> FunctionDispatch {
        FunctionDispatch::PureBuiltins
    }
}

fn evaluation_error(error: ExpressionError, path: &str) -> TemplateError {
    let mut error = error;
    while let ExpressionError::Callback { source, .. } = error { error = *source; }
    match &error {
        ExpressionError::Call(binding) => expressions::binding_error(binding, path),
        ExpressionError::ContractViolation { function, .. }
            if crate::markdown::compose::expression::functions::builtin_slot_class(function)
                != Some(crate::markdown::compose::expression::functions::SlotClass::Pure) =>
        {
            TemplateError::typed("expression/not-allowed", path, TemplateReason::EffectfulCall, Some(function.clone()), &error)
        }
        _ => TemplateError::typed("expression/malformed", path, TemplateReason::InvalidExpression, None, &error),
    }
}

fn slot_value(slot: &Slot, lookup: &FactsLookup<'_>, quoted: &str, path: &str) -> Result<String, TemplateError> {
    let value = if let Some(expr) = &slot.expression {
        let value = if slot.intrinsic { evaluate(&expressions::lower_intrinsic(expr, quoted), lookup) } else { evaluate(expr, lookup) };
        scalar_string(&value.map_err(|error| evaluation_error(error, path))?)
    } else { slot.literal.clone() };
    Ok(value.chars().filter_map(|ch| if matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}') { Some(' ') } else if ch.is_control() { None } else { Some(ch) }).collect())
}
fn substitute(text: &str, slots: &[Slot], lookup: &FactsLookup<'_>, quoted: &str, path: &str) -> Result<String, TemplateError> {
    let values = slots.iter().map(|slot| Ok((slot.marker.clone(), slot_value(slot, lookup, quoted, path)?))).collect::<Result<Vec<_>, TemplateError>>()?;
    Ok(replace_once(text, &values))
}
fn replace_once(text: &str, values: &[(String, String)]) -> String {
    let mut output = String::new();
    let mut rest = text;
    while let Some((offset, marker, value)) = values.iter().filter_map(|(marker, value)| rest.find(marker).map(|offset| (offset, marker, value))).min_by_key(|row| row.0) {
        output.push_str(&rest[..offset]); output.push_str(value); rest = &rest[offset + marker.len()..];
    }
    output.push_str(rest); output
}
fn replace_node(node: &mut RenderNode, values: &[(String, String)]) {
    match &mut node.kind {
        NodeKind::Text { value } | NodeKind::InlineCode { value } => *value = replace_once(value, values),
        _ => {}
    }
    if let NodeKind::Section { heading, .. } = &mut node.kind { for child in heading { replace_node(child, values); } }
    if let Some(children) = node.children_mut() { for child in children { replace_node(child, values); } }
}

/// Read a default without preparing or executing any template expression.
pub(crate) fn declared_severity(source: &str) -> Result<EventSeverity, TemplateError> {
    let (frontmatter, _) = schema::frontmatter(source)?;
    match schema::required_text(&frontmatter, "severity")? {
        "error" => Ok(EventSeverity::Error), "warn" => Ok(EventSeverity::Warn),
        "info" => Ok(EventSeverity::Info), "debug" => Ok(EventSeverity::Debug),
        _ => Err(TemplateError::schema("severity", "expected error, warn, info, or debug")),
    }
}

pub(crate) fn example_cause_code(source: &str) -> Result<Option<Classification>, TemplateError> {
    let (frontmatter, _) = schema::frontmatter(source)?;
    let example = schema::required_map(&frontmatter, "example")?;
    let Some(cause) = example.get("cause") else { return Ok(None); };
    let cause = cause.as_object().ok_or_else(|| TemplateError::schema("example.cause", "required mapping"))?;
    schema::required_text_at(cause, "example.cause", "code")?.parse().map(Some).map_err(|error| TemplateError::schema("example.cause.code", error))
}

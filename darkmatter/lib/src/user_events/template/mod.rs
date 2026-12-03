//! Passive admission and literal-safe evaluation of compiled user-event templates.

mod expressions;
mod schema;

use renderable::tree::{Document, NodeKind, RenderNode, SourceDescriptor};
use renderable::tree::render::markdown::{MarkdownRenderOptions, render_markdown_document};
use serde_json::Value;
use simplified_schema::{SchemaShape, SimplifiedSchema};

use super::{Classification, ClassificationPrefix, EventFacts, EventSeverity};
use crate::markdown::compose::expression::{Expr, EvaluationLookup, evaluate, scalar_string};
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
}

impl TemplateError {
    pub(super) fn new(code: &str, path: &str, message: impl ToString) -> Self {
        Self { classification: code.parse().expect("registered template error"), path: path.into(), message: message.to_string(), offset: 0 }
    }
    pub(super) fn schema(path: &str, message: impl ToString) -> Self {
        Self::new("schema/malformed", path, message)
    }
}

/// A message and the literal-safe tree from which its Markdown was lowered.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct PreparedMessage {
    pub title: String,
    pub message: String,
    pub document: Document,
}

#[derive(Debug, Clone)]
pub(super) struct Slot {
    marker: String,
    expression: Option<Expr>,
    literal: String,
}

/// A checked declaration whose preparation never evaluates an expression.
#[derive(Debug, Clone)]
pub struct PreparedTemplate {
    prefix: String,
    severity: EventSeverity,
    title: String,
    body: String,
    detail: Value,
    detail_schema: SimplifiedSchema,
    facts_schema: SimplifiedSchema,
    facts_shape: SchemaShape,
    example: Value,
    title_slots: Vec<Slot>,
    body_slots: Vec<Slot>,
    document: Document,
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
        Self::parse_unlocated(prefix, source, cause_severity).map_err(|error| schema::locate(error, source))
    }

    fn parse_unlocated(prefix: &str, source: &str, cause_severity: Option<EventSeverity>) -> Result<Self, TemplateError> {
        let mut prepared = Self::declaration_unlocated(prefix, source, cause_severity)?;
        let (title, title_slots) = expressions::prepare(&prepared.title, &prepared.facts_schema, true)?;
        let (body, body_slots) = expressions::prepare(&prepared.body, &prepared.facts_schema, false)?;
        let (document, _) = fold_markdown_to_document(SourceDescriptor::Virtual { name: prefix.into() }, &body);
        expressions::check_positions(&document.root, &body_slots)?;
        prepared.title = title;
        prepared.title_slots = title_slots;
        prepared.body_slots = body_slots;
        prepared.document = document;
        Ok(prepared)
    }

    /// Prepare the facts declaration while an editor may hold incomplete body text.
    pub fn parse_declaration(prefix: &str, source: &str) -> Result<Self, TemplateError> {
        let prepared = Self::declaration_unlocated(prefix, source, None).map_err(|error| schema::locate(error, source))?;
        schema::validate_embedded_cause_detail(prepared.example()).map_err(|error| schema::locate(error, source))?;
        Ok(prepared)
    }

    fn declaration_unlocated(prefix: &str, source: &str, cause_severity: Option<EventSeverity>) -> Result<Self, TemplateError> {
        let _: ClassificationPrefix = prefix.parse().map_err(|e| TemplateError::schema("code", e))?;
        let (frontmatter, body) = schema::frontmatter(source)?;
        for key in frontmatter.keys() {
            if !matches!(key.as_str(), "title" | "severity" | "$schema" | "example") {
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
        let declaration = schema::required_map(&frontmatter, "$schema")?;
        if declaration.len() != 1 || !declaration.contains_key("detail") {
            return Err(TemplateError::schema("$schema", "declare only the closed inline detail object"));
        }
        let detail = declaration["detail"].clone();
        schema::check_detail(&detail, "$schema.detail")?;
        let detail_schema = schema::compile(&detail, "$schema.detail")?;
        let (facts_schema, facts_shape) = schema::facts_schema(&detail)?;
        let mut example = Value::Object(schema::required_map(&frontmatter, "example")?.clone());
        let cause_severity = if let Some(severity) = cause_severity { Some(severity) }
            else { schema::cause_severity(&example)? };
        schema::normalize_example(&mut example, severity, cause_severity)?;
        let code: Classification = example["code"].as_str().expect("normalized code").parse()
            .map_err(|e| TemplateError::schema("example.code", e))?;
        if !prefix.parse::<ClassificationPrefix>().expect("checked prefix").matches(code) {
            return Err(TemplateError::schema("example.code", "example must select this template"));
        }
        let (document, _) = fold_markdown_to_document(SourceDescriptor::Virtual { name: prefix.into() }, &body);
        let prepared = Self { prefix: prefix.into(), severity, title, body, detail, detail_schema, facts_schema, facts_shape, example,
            title_slots: Vec::new(), body_slots: Vec::new(), document };
        prepared.validate_facts(&prepared.example).map_err(|mut error| { error.path = if error.path.is_empty() { "example".into() } else { format!("example.{}", error.path) }; error })?;
        Ok(prepared)
    }

    pub fn prefix(&self) -> &str { &self.prefix }
    pub fn severity(&self) -> EventSeverity { self.severity }
    pub fn detail_schema(&self) -> &SimplifiedSchema { &self.detail_schema }
    pub fn detail_declaration(&self) -> &Value { &self.detail }
    pub fn facts_schema(&self) -> &SimplifiedSchema { &self.facts_schema }
    pub fn facts_shape(&self) -> &SchemaShape { &self.facts_shape }
    pub fn example(&self) -> &Value { &self.example }

    pub fn validate_facts(&self, facts: &Value) -> Result<(), TemplateError> {
        schema::validate_identity(facts)?;
        let code: Classification = facts["code"].as_str().expect("validated code").parse().expect("validated classification");
        if !self.prefix.parse::<ClassificationPrefix>().expect("prepared prefix").matches(code) {
            return Err(TemplateError::schema("code", "facts do not select this template"));
        }
        self.facts_schema.validate_strict(facts).map_err(|e| schema::validation_error(e, ""))?;
        let detail = facts.get("detail").ok_or_else(|| TemplateError::schema("detail", "detail is required"))?;
        self.detail_schema.validate_strict(detail).map_err(|e| schema::validation_error(e, "detail"))?;
        schema::validate_optional_nulls(facts, &self.detail_schema)?;
        Ok(())
    }

    pub fn check_inherits(&self, parent: &PreparedTemplate) -> Result<(), TemplateError> {
        for key in parent.detail.as_object().expect("detail mapping").keys().filter(|key| !key.starts_with('$')) {
            let old = parent.detail_schema.query_steps(&[simplified_schema::completion::PathStep::Key(key)])
                .ok_or_else(|| TemplateError::schema(key, "missing inherited field"))?;
            let new = self.detail_schema.query_steps(&[simplified_schema::completion::PathStep::Key(key)])
                .ok_or_else(|| TemplateError::schema(key, "missing inherited field"))?;
            if schema::normalized_field(&parent.detail_schema, key)? != schema::normalized_field(&self.detail_schema, key)?
                || old.is_required() != new.is_required()
                || !simplified_schema::is_definition_subtype_with_definitions(new.def(), old.def(), new.definitions())
                || !simplified_schema::is_definition_subtype_with_definitions(old.def(), new.def(), old.definitions()) {
                return Err(TemplateError::schema(&format!("$schema.detail.{key}"), "inherited type, constraints, and presence must be preserved"));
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
        self.validate_facts(facts)?;
        let lookup = FactsLookup(facts);
        let title = substitute(&self.title, &self.title_slots, &lookup)?;
        if title.trim().is_empty() || title.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')) {
            return Err(TemplateError::schema("title", "evaluated title must be nonempty single-line text"));
        }
        let substitutions = self.body_slots.iter().map(|slot| Ok((slot.marker.clone(), slot_value(slot, &lookup)?)))
            .collect::<Result<Vec<_>, TemplateError>>()?;
        let mut document = self.document.clone();
        replace_node(&mut document.root, &substitutions);
        let message = render_markdown_document(&document, &MarkdownRenderOptions::default())
            .map_err(|e| TemplateError::schema("body", e))?.output;
        Ok(PreparedMessage { title, message, document })
    }
}

struct FactsLookup<'a>(&'a Value);
impl EvaluationLookup for FactsLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        let mut value = self.0;
        for key in path.split('.') { value = value.get(key)?; }
        Some(value.clone())
    }
}
fn slot_value(slot: &Slot, lookup: &FactsLookup<'_>) -> Result<String, TemplateError> {
    let value = if let Some(expr) = &slot.expression {
        scalar_string(&evaluate(expr, lookup).map_err(|e| TemplateError::new("expression/malformed", "body", e))?)
    } else { slot.literal.clone() };
    Ok(value.chars().filter_map(|ch| if matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}') { Some(' ') } else if ch.is_control() { None } else { Some(ch) }).collect())
}
fn substitute(text: &str, slots: &[Slot], lookup: &FactsLookup<'_>) -> Result<String, TemplateError> {
    let values = slots.iter().map(|slot| Ok((slot.marker.clone(), slot_value(slot, lookup)?))).collect::<Result<Vec<_>, TemplateError>>()?;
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
    schema::required_text(cause, "code")?.parse().map(Some).map_err(|error| TemplateError::schema("example.cause.code", error))
}

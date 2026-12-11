use serde_json::{Map, Value, json};
use simplified_schema::{SchemaRoot, SchemaShape, SimplifiedSchema};

use super::{EventSeverity, TemplateError};
use crate::user_events::Classification;

pub(super) fn frontmatter(source: &str) -> Result<(Map<String, Value>, String), TemplateError> {
    let mut lines = source.split_inclusive('\n');
    if lines.next().map(str::trim_end) != Some("---") {
        return Err(TemplateError::schema("", "template requires YAML frontmatter"));
    }
    let start = source.find('\n').unwrap_or(source.len()) + 1;
    let mut end = start;
    for line in lines {
        if line.trim_end() == "---" {
            let map = crate::markdown::parse_yaml_map_rejecting_duplicates(&source[start..end])
                .map_err(|e| {
                    let mut error = TemplateError::schema("", &e);
                    if let Some(location) = e.location() {
                        let prefix = source[start..end].split_inclusive('\n').take(location.line().saturating_sub(1)).map(str::len).sum::<usize>();
                        let line = source[start + prefix..end].split('\n').next().unwrap_or("");
                        let column = line.char_indices().nth(location.column().saturating_sub(1)).map_or(line.len(), |(offset, _)| offset);
                        error.offset = start + prefix + column;
                    }
                    error
                })?.map;
            return Ok((map.into_iter().collect(), source[end + line.len()..].to_string()));
        }
        end += line.len();
    }
    Err(TemplateError::schema("", "template frontmatter has no closing fence"))
}

pub(super) fn required_text<'a>(map: &'a Map<String, Value>, key: &str) -> Result<&'a str, TemplateError> {
    map.get(key).and_then(Value::as_str).filter(|text| !text.trim().is_empty())
        .ok_or_else(|| TemplateError::schema(key, "required nonempty text"))
}
/// [`required_text`] of the mapping at `at`.
pub(super) fn required_text_at<'a>(map: &'a Map<String, Value>, at: &str, key: &str) -> Result<&'a str, TemplateError> {
    required_text(map, key).map_err(|error| TemplateError { path: format!("{at}.{key}"), ..error })
}
pub(super) fn required_map<'a>(map: &'a Map<String, Value>, key: &str) -> Result<&'a Map<String, Value>, TemplateError> {
    map.get(key).and_then(Value::as_object).ok_or_else(|| TemplateError::schema(key, "required mapping"))
}

pub(super) fn check_detail(detail: &Value, path: &str) -> Result<(), TemplateError> {
    if !detail.is_object() || detail.pointer("/$constraints/closed") != Some(&Value::Bool(true)) {
        return Err(TemplateError::schema(path, "detail must be a closed inline object"));
    }
    let yaml = serde_yaml_ng::to_value(detail).map_err(|e| TemplateError::schema(path, e))?;
    let root = simplified_schema::parse_yaml_schema(&yaml).map_err(|e| TemplateError::schema(path, e))?;
    fn check_atom(atom: &simplified_schema::PropertyAtom, path: &str) -> Result<(), TemplateError> {
        use simplified_schema::{Constraint, TypeExpr};
        if atom.constraints.iter().chain(&atom.array_constraints).any(|constraint| matches!(constraint,
            Constraint::Default(_) | Constraint::Example(_) | Constraint::Eager) || !constraint.slots().is_empty()) {
            return Err(TemplateError::schema(path, "defaults, file rules, examples, and slots are forbidden in template declarations"));
        }
        match &atom.ty {
            TypeExpr::Imported { .. } | TypeExpr::Slot(_) => return Err(TemplateError::schema(path, "imports and slots are forbidden in template declarations")),
            TypeExpr::InlineObject(child) => shape(child, path)?,
            TypeExpr::Union(arms) => for value in arms { check_atom(value, path)?; },
            TypeExpr::Tuple(tuple) => {
                for element in &tuple.elements { definition(&element.def, path)?; }
                if let Some(spread) = &tuple.spread { check_atom(spread, path)?; }
            }
            TypeExpr::Function(_) | TypeExpr::Ref(_) => return Err(TemplateError::schema(path, "only concrete data declarations are allowed in template detail")),
            TypeExpr::Primitive(_) => {}
        }
        Ok(())
    }
    fn definition(value: &simplified_schema::PropertyDef, path: &str) -> Result<(), TemplateError> {
        match value {
            simplified_schema::PropertyDef::Single(value) => check_atom(value, path),
            simplified_schema::PropertyDef::Union(values) => { for value in values { check_atom(value, path)?; } Ok(()) }
        }
    }
    fn shape(value: &SchemaShape, path: &str) -> Result<(), TemplateError> {
        if value.composition.is_some() { return Err(TemplateError::schema(path, "schema composition is forbidden in template declarations")); }
        for (key, value) in &value.properties {
            definition(value, &format!("{path}.{key}"))?;
        }
        for pattern in &value.pattern_keys { definition(&pattern.def, path)?; }
        Ok(())
    }
    let SchemaRoot::Single(value) = root else { return Err(TemplateError::schema(path, "detail must be a single object")); };
    shape(&value, path)
}
pub(super) fn compile(value: &Value, path: &str) -> Result<SimplifiedSchema, TemplateError> {
    let text = biscuit_file::to_yaml_string(&json!({"$schema":value}), biscuit_file::Indentation::default()).map_err(|e| TemplateError::schema(path, e))?;
    // A template's schema lives for the process, so it must not occupy, or
    // evict a document's validator from, the shared cache editors bound.
    let schema = SimplifiedSchema::try_from(text.as_str()).map_err(|e| TemplateError::schema(path, e))?
        .with_private_validator_cache();
    schema.to_json_schema().map_err(|e| TemplateError::schema(path, e))?;
    Ok(schema)
}

/// The shipped facts object every template's declaration starts from, and
/// its `cause` property. Both are the same for every template, so they are
/// resolved from the shipped sources once per process.
fn shipped_facts() -> Result<&'static (SchemaShape, simplified_schema::PropertyDef), TemplateError> {
    static SHIPPED: std::sync::OnceLock<Result<(SchemaShape, simplified_schema::PropertyDef), TemplateError>> =
        std::sync::OnceLock::new();
    SHIPPED
        .get_or_init(|| {
            let value = serde_yaml_ng::to_value(json!({"facts":"event_facts@darkmatter:user-event", "cause":"event_facts@darkmatter:user-event"}))
                .map_err(|e| TemplateError::schema("$schema", e))?;
            let (resolved, _) = simplified_schema::resolve::prepare_embedded_catalog_declaration(
                &value, "darkmatter/user-events/template.md", &[], simplified_schema::resolve::Sharing::Off,
                crate::markdown::schemas::embedded::SHIPPED_SOURCES,
            ).map_err(|e| TemplateError::schema("$schema", e))?;
            let SchemaRoot::Single(wrapper) = resolved.simplified.as_ref().expect("resolved facts shape") else { unreachable!() };
            let shape = simplified_schema::nested_property_shape_with_definitions(wrapper, &Value::Null, &["facts"], &resolved.definitions)
                .ok_or_else(|| TemplateError::schema("$schema", "shipped facts must be an object"))?;
            Ok((shape, wrapper.properties["cause"].clone()))
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub(super) fn facts_schema(detail: &Value) -> Result<(SimplifiedSchema, SchemaShape), TemplateError> {
    crate::note_work!(UserEventFactsPreparation);
    let (shipped, cause) = shipped_facts()?;
    let mut shape = shipped.clone();
    let yaml = serde_yaml_ng::to_value(json!({"detail":detail})).map_err(|e| TemplateError::schema("$schema.detail", e))?;
    let SchemaRoot::Single(detail_shape) = simplified_schema::parse_yaml_schema(&yaml).map_err(|e| TemplateError::schema("$schema.detail", e))? else { unreachable!() };
    shape.properties.extend(detail_shape.properties);
    shape.properties.insert("cause".into(), cause.clone());
    for key in ["origin", "disposition"] {
        if let Some(definition) = shape.properties.get_mut(key) {
            let atoms = match definition { simplified_schema::PropertyDef::Single(atom) => std::slice::from_mut(atom), simplified_schema::PropertyDef::Union(atoms) => atoms.as_mut_slice() };
            for atom in atoms { atom.constraints.retain(|constraint| !matches!(constraint, simplified_schema::Constraint::Required)); }
        }
    }

    let mut declaration = Map::new();
    declaration.insert("$constraints".into(), json!({"closed":true}));
    for (key, definition) in &shape.properties {
        declaration.insert(key.clone(), if key == "detail" { detail.clone() } else { Value::String(simplified_schema::simplified::serialize::serialize_property_def(definition)) });
    }
    let schema = compile(&Value::Object(declaration), "$schema")?;
    Ok((schema, shape))
}

/// Fill in the facts an example leaves out; `at` is its path in the template.
pub(super) fn normalize_example(value: &mut Value, at: &str, severity: EventSeverity, cause_severity: Option<EventSeverity>) -> Result<(), TemplateError> {
    let map = value.as_object_mut().ok_or_else(|| TemplateError::schema(at, "required mapping"))?;
    let code: Classification = required_text_at(map, at, "code")?.parse().map_err(|e| TemplateError::schema(&format!("{at}.code"), e))?;
    for (key, derived) in [("type", code.type_segment()), ("subtype", code.subtype())] {
        if let Some(existing) = map.get(key) && existing != derived { return Err(TemplateError::schema(&format!("{at}.{key}"), "field does not match code")); }
        map.insert(key.into(), json!(derived));
    }
    if let Some(kind) = code.kind() {
        if map.get("kind").is_some_and(|value| value != kind) { return Err(TemplateError::schema(&format!("{at}.kind"), "field does not match code")); }
        map.insert("kind".into(), json!(kind));
    } else if map.contains_key("kind") { return Err(TemplateError::schema(&format!("{at}.kind"), "code has no kind")); }
    map.entry("severity").or_insert(json!(severity));
    match map.get("app") {
        None => { map.insert("app".into(), json!("md")); }
        Some(Value::String(app)) if matches!(app.as_str(), "md" | "claudine" | "dmls") => {}
        Some(_) => return Err(TemplateError::schema(&format!("{at}.app"), "expected md, claudine, or dmls")),
    }
    for key in ["trail", "related"] { map.entry(key).or_insert(json!([])); }
    for key in ["at", "retry_at"] {
        if let Some(time) = map.get(key) {
            let parsed = time.as_str().ok_or_else(|| TemplateError::schema(&format!("{at}.{key}"), "expected RFC 3339 timestamp"))?
                .parse::<chrono::DateTime<chrono::FixedOffset>>().map_err(|error| TemplateError::schema(&format!("{at}.{key}"), error))?;
            map.insert(key.into(), json!(crate::user_events::record::utc_text(parsed.with_timezone(&chrono::Utc))));
        } else if key == "at" { return Err(TemplateError::schema(&format!("{at}.at"), "timestamp is required")); }
    }
    if let Some(cause) = map.get_mut("cause") {
        if cause.get("cause").is_some() { return Err(TemplateError::schema(&format!("{at}.cause.cause"), "nested causes are forbidden")); }
        normalize_example(cause, &format!("{at}.cause"), cause_severity.unwrap_or(severity), None)?;
    }
    Ok(())
}

pub(super) fn validate_optional_nulls(facts: &Value, detail: &SimplifiedSchema) -> Result<(), TemplateError> {
    fn fixed(value: &Value, path: &str) -> Result<(), TemplateError> {
        match value {
            Value::Object(fields) => for (key, value) in fields {
                if key == "detail" { continue; }
                let path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
                if value.is_null() { return Err(TemplateError::schema(&path, "explicit null is not an omitted fact")); }
                fixed(value, &path)?;
            },
            Value::Array(items) => for (index, value) in items.iter().enumerate() { fixed(value, &format!("{path}.{index}"))?; },
            _ => {}
        }
        Ok(())
    }
    fixed(facts, "")?;
    fn walk<'a>(value: &'a Value, schema: &SimplifiedSchema, steps: &mut Vec<simplified_schema::completion::PathStep<'a>>, path: &str) -> Result<(), TemplateError> {
        if value.is_null() && schema.query_steps(steps).is_some_and(|view| !explicit_null(view.def())) {
            return Err(TemplateError::schema(&format!("detail{path}"), "null is not admitted by this declaration"));
        }
        match value {
            Value::Object(map) => for (key, child) in map {
                steps.push(simplified_schema::completion::PathStep::Key(key));
                walk(child, schema, steps, &format!("{path}.{key}"))?;
                steps.pop();
            },
            Value::Array(items) => for (index, child) in items.iter().enumerate() {
                steps.push(simplified_schema::completion::PathStep::Index(index));
                walk(child, schema, steps, &format!("{path}.{index}"))?;
                steps.pop();
            },
            _ => {}
        }
        Ok(())
    }
    walk(&facts["detail"], detail, &mut Vec::new(), "")
}

pub(super) fn validation_error(error: simplified_schema::ValidationFailure, prefix: &str) -> TemplateError {
    if let Some(problem) = error.problems().first() {
        // An undeclared key's pointer names the mapping holding it.
        let path = [prefix].into_iter().chain(problem.instance_path.segments().iter().map(String::as_str))
            .chain(problem.offending_property.as_deref())
            .filter(|part| !part.is_empty()).collect::<Vec<_>>().join(".");
        TemplateError::schema(&path, &problem.message)
    } else { TemplateError::schema(prefix, format!("{error:?}")) }
}
pub(in crate::user_events) fn locate(error: TemplateError, source: &str) -> TemplateError {
    locate_all(vec![error], source).pop().expect("one located error")
}

/// [`locate`] for several errors of one source, parsing its frontmatter once.
pub(super) fn locate_all(mut errors: Vec<TemplateError>, source: &str) -> Vec<TemplateError> {
    if errors.is_empty() { return errors; }
    let Ok(Some(extracted)) = biscuit_file::frontmatter::extract_frontmatter_block(source) else { return errors; };
    let positions = simplified_schema::positions::build_position_map(extracted.yaml);
    for error in &mut errors {
        // The YAML loader already placed a refusal that names no field.
        if error.path.is_empty() && error.offset > 0 { continue; }
        // `body` is the Markdown body unless the frontmatter writes that key,
        // which is refused before any body is read.
        if error.path == "body" && positions.exact_offset(&[], Some("body")).is_none() {
            error.offset += extracted.body_span.start;
            continue;
        }
        let parts = error.path.split('.').collect::<Vec<_>>();
        let field = deepest_field(&positions, &mut Vec::new(), &parts);
        error.offset = extracted.yaml_span.start + field.map_or(0, |(_, offset)| offset);
    }
    errors
}

/// The offset of the deepest authored key or list element on the dotted path
/// `parts` below `parent`, and how many parts reach it. A key may itself hold
/// dots, so each run of parts is also tried as one key.
fn deepest_field(positions: &simplified_schema::positions::PositionMap, parent: &mut Vec<String>, parts: &[&str]) -> Option<(usize, usize)> {
    let mut deepest: Option<(usize, usize)> = None;
    for len in 1..=parts.len() {
        let key = parts[..len].join(".");
        let key_offset = positions.exact_offset(parent, Some(&key));
        parent.push(key);
        if let Some(offset) = key_offset.or_else(|| positions.exact_offset(parent, None)) {
            let found = deepest_field(positions, parent, &parts[len..]).map_or((len, offset), |(below, offset)| (len + below, offset));
            if deepest.is_none_or(|(reached, _)| found.0 > reached) { deepest = Some(found); }
        }
        parent.pop();
    }
    deepest
}

fn explicit_null(definition: &simplified_schema::PropertyDef) -> bool {
    use simplified_schema::{PropertyDef, TypeExpr, SimplifiedType};
    let admits = |atom: &simplified_schema::PropertyAtom| matches!(atom.ty, TypeExpr::Primitive(SimplifiedType::Null | SimplifiedType::Unknown));
    match definition { PropertyDef::Single(atom) => admits(atom), PropertyDef::Union(atoms) => atoms.iter().any(admits) }
}

pub(super) fn validate_identity(facts: &Value) -> Result<(), TemplateError> {
    let map = facts.as_object().ok_or_else(|| TemplateError::schema("", "event facts must be a mapping"))?;
    let code: Classification = required_text(map, "code")?.parse().map_err(|error| TemplateError::schema("code", error))?;
    for (key, expected) in [("type", Some(code.type_segment())), ("subtype", Some(code.subtype())), ("kind", code.kind())] {
        if map.get(key).and_then(Value::as_str) != expected || (expected.is_none() && map.contains_key(key)) {
            return Err(TemplateError::schema(key, "field does not match code"));
        }
    }
    if map.contains_key("origin") != map.contains_key("disposition")
        || (matches!(facts["severity"].as_str(), Some("warn" | "error")) && !map.contains_key("origin")) {
        return Err(TemplateError::schema("origin", "origin and disposition are required together for actionable events"));
    }
    for key in ["at", "retry_at"] {
        if let Some(value) = map.get(key)
            && value.as_str().and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok()).is_none() {
            return Err(TemplateError::schema(key, "expected RFC 3339 timestamp"));
        }
    }
    if let Some(cause) = map.get("cause") {
        if cause.get("cause").is_some() { return Err(TemplateError::schema("cause.cause", "nested causes are forbidden")); }
        validate_identity(cause).map_err(|mut error| { error.path = format!("cause.{}", error.path); error })?;
    }
    Ok(())
}

pub(super) fn cause_severity(example: &Value) -> Result<Option<EventSeverity>, TemplateError> {
    let Some(cause) = example.get("cause") else { return Ok(None); };
    if cause.get("severity").is_some() { return Ok(None); }
    let cause = cause.as_object().ok_or_else(|| TemplateError::schema("example.cause", "required mapping"))?;
    let code: Classification = required_text_at(cause, "example.cause", "code")?.parse().map_err(|error| TemplateError::schema("example.cause.code", error))?;
    let selected = crate::user_events::embedded_templates::EMBEDDED_TEMPLATES.iter()
        .filter(|(prefix, _)| prefix.parse::<crate::user_events::ClassificationPrefix>().is_ok_and(|prefix| prefix.matches(code)))
        .max_by_key(|(prefix, _)| prefix.len());
    selected.map(|(_, source)| super::declared_severity(source)).transpose()
}

pub(super) fn validate_embedded_cause_detail(example: &Value) -> Result<(), TemplateError> {
    let Some(cause) = example.get("cause") else { return Ok(()); };
    let code: Classification = cause["code"].as_str().expect("normalized cause code").parse().expect("normalized cause classification");
    let schema = crate::user_events::catalog::embedded_detail(code)
        .map_err(|error| TemplateError { path: "example.cause.detail".into(), ..error })?
        .ok_or_else(|| TemplateError::schema("example.cause.code", "cause has no embedded detail declaration"))?
        .schema();
    schema.validate_strict(&cause["detail"]).map_err(|error| validation_error(error, "example.cause.detail"))?;
    validate_optional_nulls(cause, schema).map_err(|mut error| { error.path = format!("example.cause.{}", error.path); error })
}

pub(super) fn normalized_field(schema: &SimplifiedSchema, key: &str) -> Result<Value, TemplateError> {
    fn remove_descriptions(value: &mut Value) {
        match value {
            Value::Object(map) => {
                for key in ["description", "title", "examples", "$comment"] { map.remove(key); }
                for (key, value) in map {
                    remove_descriptions(value);
                    if matches!(key.as_str(), "enum" | "required" | "anyOf" | "allOf" | "oneOf")
                        && let Value::Array(items) = value { items.sort_by_key(Value::to_string); }
                }
            }
            Value::Array(items) => for item in items { remove_descriptions(item); },
            _ => {}
        }
    }
    let json = schema.to_json_schema().map_err(|error| TemplateError::schema("$schema.detail", error))?;
    let mut field = json["properties"][key].clone();
    remove_descriptions(&mut field);
    Ok(field)
}

/// The shape of `detail-usage`: a mapping from declaration path to a
/// consumer. Whether each path is declared, read, or proven is decided later
/// by usage accounting.
pub(super) fn detail_usage(value: &Value) -> Result<std::collections::BTreeMap<String, super::UsageConsumer>, TemplateError> {
    use super::{TemplateReason, UsageConsumer};
    let Value::Object(entries) = value else {
        return Err(TemplateError::typed("schema/invalid-type", "detail-usage", TemplateReason::InvalidDetailUsageShape, None,
            "detail-usage must be a mapping from detail path to consumer"));
    };
    let mut usage = std::collections::BTreeMap::new();
    for (path, consumer) in entries {
        let at = format!("detail-usage.{path}");
        let consumer = match consumer {
            Value::String(text) if text == "lifecycle" => UsageConsumer::Lifecycle,
            Value::String(text) if text == "report" => UsageConsumer::Report,
            Value::String(text) if !text.trim().is_empty() => return Err(TemplateError::typed("schema/unknown", &at, TemplateReason::UnknownConsumer, Some(text.clone()),
                "expected consumer lifecycle or report")),
            _ => return Err(TemplateError::typed("schema/invalid-type", &at, TemplateReason::InvalidConsumerType, Some(path.clone()),
                "a consumer is the text lifecycle or report")),
        };
        usage.insert(path.clone(), consumer);
    }
    Ok(usage)
}

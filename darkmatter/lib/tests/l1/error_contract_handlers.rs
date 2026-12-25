//! Every code a built-in host reports gives a lifecycle handler typed facts:
//! its own example is a valid record, and whatever its template or the
//! documentation offers a handler has a type.

use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::DarkmatterSchemas;
use darkmatter::user_events::Classification;
use darkmatter::user_events::catalog::embedded_catalog;
use darkmatter::user_events::inspection::{EventTypeCatalog, RecordFacts, TypedEventField, TypedEventMembers};
use darkmatter::user_events::template::UsageConsumer;
use serde_json::{Value, json};
use simplified_schema::completion::PathStep;
use simplified_schema::{Constraint, SimplifiedType, TypeExpr};

const HOSTS: [&str; 2] = ["md", "claudine"];

fn index(host: &str) -> &'static EventTypeCatalog {
    EventTypeCatalog::builtin(host).unwrap()
}

/// The classified codes of `host`, without its routine cancellation.
fn codes(host: &str) -> impl Iterator<Item = (&'static str, Classification)> {
    index(host).codes().filter_map(|code| Some((code, code.parse().ok()?)))
}

/// `functions[].cause` or `consulted[0].why` as steps.
fn steps(path: &str) -> Vec<PathStep<'_>> {
    path.split('.').flat_map(|segment| {
        let (name, item) = segment.split_once('[').map_or((segment, false), |(name, _)| (name, true));
        std::iter::once(PathStep::Key(name)).chain(item.then_some(PathStep::Index(0)))
    }).collect()
}

/// The members at `path`, where `proven` holds each record's selectors as
/// `("cause", "code", "shell/failed")`; `""` is `err` itself.
fn members(host: &str, path: &[PathStep<'_>], proven: &[(&str, &'static str, String)]) -> TypedEventMembers {
    index(host).record_members(path, &|record| {
        let at: Vec<&str> = record.iter().filter_map(|step| match step { PathStep::Key(key) => Some(*key), PathStep::Index(_) => None }).collect();
        let at = at.join(".");
        RecordFacts {
            selectors: proven.iter().filter(|(of, _, _)| *of == at).map(|(_, member, value)| (*member, value.clone())).collect(),
            present: false,
        }
    })
}

/// The member `path` names, when it has a type a handler can rely on.
fn fact(host: &str, path: &str, proven: &[(&str, &'static str, String)]) -> Result<TypedEventField, String> {
    let steps = steps(path);
    let (name, parent) = match steps.as_slice() {
        [parent @ .., PathStep::Key(name)] | [parent @ .., PathStep::Key(name), PathStep::Index(_)] => (*name, parent),
        _ => return Err(format!("{path}: not a member")),
    };
    let field = members(host, parent, proven).fields.into_iter().find(|field| field.name == name)
        .ok_or_else(|| format!("{path}: not declared"))?;
    match untyped(&field) {
        true => Err(format!("{path}: no type")),
        false => Ok(field),
    }
}

fn untyped(field: &TypedEventField) -> bool {
    !field.is_typed() || field.arms.iter().any(|arm| match &arm.ty {
        TypeExpr::InlineObject(shape) => shape.properties.is_empty() || !shape.pattern_keys.is_empty(),
        TypeExpr::Primitive(kind) => matches!(kind, SimplifiedType::Object | SimplifiedType::Unknown) || kind.as_keyword() == "any",
        _ => true,
    })
}

#[test]
fn every_codes_example_is_a_valid_error_and_a_valid_cause() {
    let catalog = embedded_catalog().unwrap();
    for host in HOSTS {
        let mut schema = serde_json::Map::new();
        let mut document = serde_json::Map::new();
        let mut named = Vec::new();
        for (index, (code, classification)) in codes(host).enumerate() {
            let template = catalog.select(classification).unwrap();
            let mut record = template.example().clone();
            let fields = record.as_object_mut().unwrap();
            for (key, value) in [
                ("code", json!(code)), ("type", json!(classification.type_segment())), ("subtype", json!(classification.subtype())), ("app", json!(host)),
            ] {
                fields.insert(key.into(), value);
            }
            match classification.kind() {
                Some(kind) => fields.insert("kind".into(), json!(kind)),
                None => fields.remove("kind"),
            };
            for (key, value) in [
                ("severity", json!(template.severity())), ("title", json!("Title")), ("message", json!("Message")), ("trail", json!([])), ("related", json!([])),
            ] {
                fields.entry(key).or_insert(value);
            }
            let mut cause = record.clone();
            cause.as_object_mut().unwrap().remove("cause");
            document.insert(format!("event{index}"), record);
            document.insert(format!("cause{index}"), cause);
            schema.insert(format!("event{index}"), json!("user_event(required)@darkmatter:user-event"));
            schema.insert(format!("cause{index}"), json!("user_event_cause(required)@darkmatter:user-event"));
            named.push(code);
        }
        assert!(named.len() > 100, "{host}: {}", named.len());
        document.insert("$schema".into(), Value::Object(schema));
        let dir = tempfile::tempdir().unwrap();
        let markdown: Markdown = format!("---\n{}---\n", serde_yaml_ng::to_string(&document).unwrap()).into();
        let report = DarkmatterSchemas::new(crate::request_support::context_at(dir.path())).validate(&markdown).unwrap();
        let problems: Vec<String> = report.problems.iter().map(|problem| {
            let index = problem.path.trim_start_matches(|c: char| !c.is_ascii_digit()).split('/').next().unwrap_or_default();
            format!("{} {}: {}", index.parse::<usize>().ok().and_then(|index| named.get(index)).unwrap_or(&""), problem.path, problem.message)
        }).collect();
        assert!(problems.is_empty(), "{host}:\n{}", problems.join("\n"));
    }
}

#[test]
fn every_fact_kept_for_handlers_has_a_type() {
    let catalog = embedded_catalog().unwrap();
    for host in HOSTS {
        let (mut wrong, mut read) = (Vec::new(), 0);
        for (code, classification) in codes(host) {
            let template = catalog.select(classification).unwrap();
            for (path, consumer) in template.detail_usage().into_iter().flatten() {
                if *consumer != UsageConsumer::Lifecycle { continue; }
                for record in ["", "cause"] {
                    let at = [record, "detail", path].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(".");
                    read += 1;
                    if let Err(problem) = fact(host, &at, &[(record, "code", code.to_string())]) { wrong.push(format!("{code}: {problem}")); }
                }
            }
        }
        // `parameters/*` keeps the caller's own value, which can be anything.
        wrong.retain(|problem| !(problem.starts_with("parameters/") && problem.ends_with("detail.value: no type")));
        assert!(wrong.is_empty(), "{host}:\n{}", wrong.join("\n"));
        assert!(read > 100, "{host}: {read}");
    }
}

/// The only facts a handler reads without a precise type, and why.
const IMPRECISE: [(&str, &str); 9] = [
    ("parameters detail.value", "the caller's own value"),
    ("parameters detail.minimum", MINIMUM),
    ("output detail.problems[].minimum", MINIMUM),
    ("parameters detail.validation_problems[].minimum", MINIMUM),
    ("parameters detail.validation_problems[].union_rules[].minimum", MINIMUM),
    ("schema detail.validation_problems[].minimum", MINIMUM),
    ("schema detail.validation_problems[].union_rules[].minimum", MINIMUM),
    ("system detail.validation_problems[].minimum", MINIMUM),
    ("system detail.validation_problems[].union_rules[].minimum", MINIMUM),
];
const MINIMUM: &str = "a schema's `min(...)`, which may be a fraction";

/// Nothing a template declares is untyped, or a number that may be a
/// fraction, apart from [`IMPRECISE`].
#[test]
fn every_declared_fact_has_a_precise_type() {
    fn walk(host: &str, code: &str, path: &str, imprecise: &mut std::collections::BTreeSet<String>) {
        let view = members(host, &steps(path), &[("", "code", code.to_string())]);
        assert!(!view.open, "{host} {code} {path}: any member may be read");
        for field in view.fields {
            let at = format!("{path}.{}", field.name);
            let fractional = field.arms.iter().any(|arm| {
                matches!(arm.ty, TypeExpr::Primitive(SimplifiedType::Number)) && !arm.constraints.contains(&Constraint::Integer)
            });
            if untyped(&field) || fractional {
                imprecise.insert(format!("{} {at}", code.split('/').next().unwrap()));
                continue;
            }
            for arm in &field.arms {
                if matches!(arm.ty, TypeExpr::InlineObject(_)) {
                    walk(host, code, &if arm.is_array { format!("{at}[]") } else { at.clone() }, imprecise);
                }
            }
        }
    }
    let mut found = std::collections::BTreeSet::new();
    for host in HOSTS {
        for (code, _) in codes(host) { walk(host, code, "detail", &mut found); }
    }
    let named: std::collections::BTreeSet<String> = IMPRECISE.iter().map(|(path, _)| (*path).to_string()).collect();
    let unnamed: Vec<_> = found.difference(&named).collect();
    let unused: Vec<_> = named.difference(&found).collect();
    assert!(unnamed.is_empty() && unused.is_empty(), "imprecise: {unnamed:?}; named but precise: {unused:?}");
}

/// The selectors and the detail paths one documented handler names.
fn documented(item: &str) -> (Vec<(&'static str, &'static str, String)>, Vec<String>) {
    let guard = regex::Regex::new(r"err\.(cause\.)?(code|type|subtype|kind) == '([^']+)'").unwrap();
    let read = regex::Regex::new(r"err\.((?:cause\.)?detail\.[a-z_]+(?:\[\d+\])?(?:\.[a-z_]+(?:\[\d+\])?)*)").unwrap();
    let proven = guard.captures_iter(item).map(|found| {
        let member = ["code", "type", "subtype", "kind"].into_iter().find(|member| *member == &found[2]).unwrap();
        (if found.get(1).is_some() { "cause" } else { "" }, member, found[3].to_string())
    }).collect();
    (proven, read.captures_iter(item).map(|found| found[1].to_string()).collect())
}

/// The handlers the documentation teaches read only facts that exist.
#[test]
fn every_documented_handler_reads_typed_facts() {
    let docs = [
        include_str!("../../../docs/errors/user-events.md"),
        include_str!("../../../docs/topics/lifecycle/error-handling.md"),
    ];
    let (mut wrong, mut checked) = (Vec::new(), 0);
    for block in docs.iter().flat_map(|doc| doc.split("\n```")).filter(|block| block.starts_with("yaml") || block.starts_with("md")) {
        for item in block.split("- when:").skip(1) {
            let (proven, reads) = documented(item);
            for read in reads {
                let record = if read.starts_with("cause.") { "cause" } else { "" };
                // Without a guard on its own record, a read says nothing.
                if !proven.iter().any(|(of, _, _)| *of == record) { continue; }
                checked += 1;
                if let Err(problem) = fact("claudine", &read, &proven) { wrong.push(format!("{proven:?}: {problem}")); }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(checked > 30, "{checked}");
}

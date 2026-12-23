//! A detail field Claudine fills from a fixed set of tokens declares every
//! one of them, read here from the Rust source that picks it.

use std::collections::BTreeSet;

use darkmatter::user_events::inspection::{EventTypeCatalog, RecordFacts};
use simplified_schema::Constraint;
use simplified_schema::completion::PathStep;

/// The values the field at `path` under `code`'s detail lists.
fn listed(code: &str, path: &str) -> BTreeSet<String> {
    let mut steps: Vec<PathStep<'_>> = std::iter::once("detail").chain(path.split('.'))
        .flat_map(|name| match name.strip_suffix("[]") {
            Some(name) => vec![PathStep::Key(name), PathStep::Index(0)],
            None => vec![PathStep::Key(name)],
        }).collect();
    let Some(PathStep::Key(name)) = steps.pop() else { panic!("{path}") };
    let index = EventTypeCatalog::builtin("claudine").unwrap();
    let view = index.record_members(&steps, &|_| RecordFacts { selectors: vec![("code", code.to_string())], present: false });
    let field = view.fields.into_iter().find(|field| field.name == name).unwrap_or_else(|| panic!("{code} {path}"));
    field.arms.iter().flat_map(|arm| &arm.constraints).filter_map(|constraint| match constraint {
        Constraint::Members(values) => Some(values.clone()),
        _ => None,
    }).flatten().collect()
}

/// Every `=> "token"` of the function `start` opens.
fn arms(source: &str, start: &str) -> BTreeSet<String> {
    let source = source.replace("\r\n", "\n");
    let from = source.find(start).unwrap_or_else(|| panic!("{start}"));
    let body = &source[from..from + source[from..].find("\n}\n").unwrap()];
    let found: BTreeSet<String> = body.split("=>").skip(1).filter_map(|arm| {
        // A token may follow a wrapped arm's opening brace.
        let arm = arm.trim_start_matches(|c: char| c.is_whitespace() || c == '{').strip_prefix('"')?;
        Some(arm[..arm.find('"')?].to_string())
    }).collect();
    assert!(found.len() > 1, "{start}");
    found
}

#[test]
fn a_fixed_set_of_tokens_is_declared_in_full() {
    let harness = include_str!("../../src/harness/error.rs");
    let kind = arms(harness, "fn file_reference_kind_slug(");
    let provenance = arms(harness, "fn root_provenance_slug(");
    let disposition = arms(harness, "fn probe_disposition_slug(");
    for code in ["parameters/missing-file", "schema/malformed-path", "schema/missing-file", "schema/not-readable", "sequence/missing-file"] {
        assert_eq!(listed(code, "resolution.kind"), kind, "{code}");
        assert_eq!(listed(code, "resolution.effective_kind"), kind, "{code}");
        assert_eq!(listed(code, "resolution.candidates[].provenance"), provenance, "{code}");
        assert_eq!(listed(code, "resolution.candidates[].disposition"), disposition, "{code}");
    }

    let failure = arms(harness, "fn file_reference_failure_slug(");
    for code in ["parameters/malformed-path", "parameters/missing-file", "sequence/missing-file", "system/file/not-readable"] {
        let declared = listed(code, "failure");
        assert!(declared.is_superset(&failure), "{code}: {declared:?}");
    }

    let class = arms(include_str!("../../src/composition/error/render/mod.rs"), "pub(super) fn document_class_name(");
    assert_eq!(listed("sequence/invalid-type", "class"), class);
    let format = arms(include_str!("../../src/composition/sequence/source.rs"), "fn line_delimited_label(");
    assert_eq!(listed("sequence/not-allowed", "format"), format);

    let activation: BTreeSet<String> = <claudine::provider::OverlayReason as strum::IntoEnumIterator>::iter()
        .map(|reason| <&'static str>::from(reason).to_string()).collect();
    for code in ["agent/launch-failed", "agent/unsupported"] {
        assert_eq!(listed(code, "activation"), activation, "{code}");
    }
}

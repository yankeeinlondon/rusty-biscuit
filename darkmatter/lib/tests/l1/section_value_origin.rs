//! Supplier × construct × route: a finding about a `prologue:`/`epilogue:`
//! value cites the supplier that won the key, never the document's
//! displaced value.
//!
//! - The document's own value (a literal, or a `{{ … }}` it computes) is
//!   located at its authored leaf.
//! - A supplied value (`--set`, a data override such as a task's `with:` or
//!   an `initialize` `set`, a `key=value` setter, `--state` filling an absent
//!   key) names its supplier and either the supplier's proven position or the
//!   document's file alone, with no line, column, or excerpt span.
//! - Removing the supplier moves the location to the authored value; fixing
//!   only the supplied value clears the finding.
//!
//! The section-shape refusal (a `null` value) keeps its own code
//! (`dm.directive.parse_failure`) and section hint on every route, at the
//! key's line when the document wrote it.

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, reference_issue_diagnostic, warning_diagnostic};
use darkmatter::markdown::compose::setters::{SetterPlan, TokenClass, classify_token};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, Supplier};
use darkmatter::markdown::reference::types::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
use darkmatter::markdown::{AuthoredSpan, Markdown};
use darkmatter::findings::Diagnostic;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;

const MISSING: &str = "dm.reference.missing_transclusion";
const SHAPE: &str = "dm.directive.parse_failure";
const DISPLACED: &str = "./old.md";
const MISSING_TARGET: &str = "./clip.md";
/// A list's first entry, inline text: an included file would receive the
/// caller's overrides too and report the same supplied value again.
const LEADING: &str = "Intro.";

/// Who wins the section key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Winner {
    /// The document's literal.
    Authored,
    /// The document's `{{ … }}`, computing the value.
    AuthoredExpression,
    /// `--set`.
    SetOverride,
    /// A data override the host names (a task's `with:`, an `initialize` `set`).
    NamedData,
    /// A data override whose supplier's position the host proves.
    PositionedData,
    /// A `key=value` setter.
    Setter,
    /// `--state`, over a document that has no value for the key.
    StateOverAbsent,
    /// `--state`, which loses to the document's own value.
    StateUnderAuthored,
}

const WINNERS: [Winner; 8] = [
    Winner::Authored,
    Winner::AuthoredExpression,
    Winner::SetOverride,
    Winner::NamedData,
    Winner::PositionedData,
    Winner::Setter,
    Winner::StateOverAbsent,
    Winner::StateUnderAuthored,
];

impl Winner {
    /// Whether the winning value is supplied rather than the document's.
    fn supplied(self) -> bool {
        !matches!(self, Self::Authored | Self::AuthoredExpression | Self::StateUnderAuthored)
    }

    /// Whether the supplier can supply a `null` (the shape variant):
    /// `--state` fills only an absent or `null` key, so never one.
    fn supplies_null(self) -> bool {
        self.supplied() && !matches!(self, Self::StateOverAbsent)
    }

    /// The phrase the finding names the supplier by.
    fn noun(self) -> Option<&'static str> {
        match self {
            Self::SetOverride => Some("a command-line override (`--set`)"),
            Self::NamedData => Some("the task's `with.SECTION`"),
            Self::PositionedData => Some("the supplier at supplier.md"),
            Self::Setter => Some("the command-line setter `SECTION="),
            Self::StateOverAbsent => Some("the composition state (`--state`)"),
            _ => None,
        }
    }
}

/// The section slot under test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Construct {
    PrologueScalar,
    PrologueEntry,
    EpilogueScalar,
}

const CONSTRUCTS: [Construct; 3] = [Construct::PrologueScalar, Construct::PrologueEntry, Construct::EpilogueScalar];

impl Construct {
    fn key(self) -> &'static str {
        match self {
            Self::PrologueScalar | Self::PrologueEntry => "prologue",
            Self::EpilogueScalar => "epilogue",
        }
    }

    /// The slot's value with `target` in the tested position.
    fn value(self, target: Value) -> Value {
        match self {
            Self::PrologueEntry => json!([LEADING, target]),
            _ => target,
        }
    }

    /// The value as YAML on the key's line, and the tested position's column.
    fn yaml(self, target: &str) -> (String, usize) {
        match self {
            Self::PrologueEntry => (format!("[{LEADING}, {target}]"), self.key().len() + 2 + 1 + LEADING.len() + 2 + 1),
            _ => (target.to_string(), self.key().len() + 3),
        }
    }
}

/// The routes that judge a section value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// Composition's refusal.
    Compose,
    /// Composition's recovery warning under the missing-transclusion allowance.
    ComposeRecovered,
    /// The shell-approval pre-flight walk.
    Preflight,
    /// Reference validation (`md validate refs`, the `md compose` check).
    Validation,
}

const ROUTES: [Route; 4] = [Route::Compose, Route::ComposeRecovered, Route::Preflight, Route::Validation];

/// A repository holding the existing `old.md` and `supplier.md`.
fn repository() -> TempDir {
    let repo = TempDir::new().unwrap();
    std::fs::create_dir_all(repo.path().join(".git")).unwrap();
    std::fs::write(repo.path().join("old.md"), "# Old\n").unwrap();
    std::fs::write(repo.path().join("supplier.md"), "with:\n  section: ./clip.md\n").unwrap();
    repo
}

fn base_request(root: &Path) -> ComposeRequest {
    let home = root.join(".home");
    std::fs::create_dir_all(&home).unwrap();
    let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
        .with_repository_root(root);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
        .with_config_snapshot(crate::request_support::shell_config(&home, &[]));
    crate::request_support::request_in(options, context)
}

/// The document's frontmatter line for the slot (line 3), as the winner
/// needs it, and the request supplying the winning `value`.
struct Case {
    text: String,
    request: ComposeRequest,
}

fn case(repo: &TempDir, winner: Winner, construct: Construct, value: Value) -> Case {
    let key = construct.key();
    let target_text = value.as_str().map(str::to_string);
    let authored_line = |target: &str| format!("{key}: {}", construct.yaml(target).0);
    let line3 = match winner {
        Winner::Authored => authored_line(target_text.as_deref().unwrap_or("null")),
        Winner::AuthoredExpression => match construct {
            Construct::PrologueEntry => format!("{key}: [{LEADING}, \"{{{{ base }}}}\"]"),
            _ => format!("{key}: \"{{{{ base }}}}\""),
        },
        Winner::StateOverAbsent => "other: x".to_string(),
        Winner::StateUnderAuthored => authored_line(target_text.as_deref().unwrap_or("null")),
        _ => authored_line(DISPLACED),
    };
    let base = target_text.clone().unwrap_or_default();
    let text = format!("---\nbase: \"{base}\"\n{line3}\n---\n\nBody.\n");
    let slot = construct.value(value.clone());
    let request = base_request(repo.path()).map_options(|options| match winner {
        Winner::Authored | Winner::AuthoredExpression => options,
        Winner::SetOverride => options.with_set_overrides(json!({ key: slot })),
        Winner::NamedData => options
            .with_data_overrides(json!({ key: slot }))
            .with_value_suppliers([(key.to_string(), Supplier::new(format!("the task's `with.{key}`")))]),
        Winner::PositionedData => {
            let text = std::fs::read_to_string(repo.path().join("supplier.md")).unwrap();
            let start = text.find("./clip.md").unwrap();
            let span = AuthoredSpan::locate(&text, start..start + "./clip.md".len()).unwrap();
            options.with_data_overrides(json!({ key: slot })).with_value_suppliers([(
                key.to_string(),
                Supplier::new("the supplier at supplier.md").written_at(repo.path().join("supplier.md"), span),
            )])
        }
        Winner::Setter => {
            let rendered = match &slot {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let token = format!("{key}={rendered}");
            let TokenClass::Setter(setter) = classify_token(&token) else { panic!("`{token}` is not a setter") };
            options.with_setters(SetterPlan::new([setter]).expect("the plan settles"))
        }
        Winner::StateOverAbsent => options.with_external_state(json!({ key: slot })),
        // The document's own value wins over the state's.
        Winner::StateUnderAuthored => options.with_external_state(json!({ key: DISPLACED })),
    });
    Case { text, request }
}

/// The one finding a route reports for `case`, or `None` when it reports none.
fn finding(repo: &TempDir, case: &Case, route: Route) -> Option<Diagnostic> {
    let path = repo.path().join("doc.md");
    std::fs::write(&path, &case.text).unwrap();
    let md = Markdown::try_from(path.as_path()).unwrap();
    let only = |records: Vec<Diagnostic>| -> Option<Diagnostic> {
        let mut records = records.into_iter().filter(|record| record.code == MISSING || record.code == SHAPE);
        let first = records.next();
        assert!(records.next().is_none(), "{route:?}: one finding per slot");
        first
    };
    match route {
        Route::Compose => md.compose_with(&case.request).err().and_then(|error| only(error_diagnostics(&error))),
        Route::ComposeRecovered => {
            let request = case.request.clone().map_options(|options| options.with_allow_missing_transclusions(true));
            match md.compose_with(&request) {
                Ok((_, report)) => only(report.warnings.iter().map(warning_diagnostic).collect()),
                Err(error) => only(error_diagnostics(&error)),
            }
        }
        Route::Preflight => md.compose_preflight(&case.request).err().and_then(|error| only(error_diagnostics(&error))),
        Route::Validation => {
            let graph = ReferenceGraphOptions::with_compose(&case.request);
            match md.validate_references(ReferenceValidationOptions::with_graph(graph)) {
                Ok(report) => only(report.issues.iter().map(reference_issue_diagnostic).collect()),
                Err(error) => only(error_diagnostics(&error)),
            }
        }
    }
}

/// Asserts `record` is located as `winner`'s value of `construct` is.
///
/// Reference validation's issues are keyed to the document they were found
/// in, so a supplier's proven position elsewhere is named, not cited, there.
fn assert_origin(record: &Diagnostic, code: &str, winner: Winner, construct: Construct, route: Route, shape: &str) {
    assert_eq!(record.code, code, "{shape}: {record:#?}");
    let source = record.source.as_ref().unwrap_or_else(|| panic!("{shape}: no source: {record:#?}"));
    let file = source.file.as_ref().unwrap_or_else(|| panic!("{shape}: no file: {record:#?}"));
    match winner {
        Winner::PositionedData if code == MISSING && route != Route::Validation => {
            assert!(file.ends_with("supplier.md"), "{shape}: {record:#?}");
            assert_eq!(source.line, Some(2), "{shape}: {record:#?}");
        }
        _ if winner.supplied() => {
            assert!(file.ends_with("doc.md"), "{shape}: {record:#?}");
            assert_eq!((source.line, source.column), (None, None), "{shape}: a supplied value has no place in the document: {record:#?}");
            assert!(record.span.is_none(), "{shape}: no excerpt of the displaced value: {record:#?}");
        }
        _ => {
            assert!(file.ends_with("doc.md"), "{shape}: {record:#?}");
            assert_eq!(source.line, Some(3), "{shape}: {record:#?}");
            if code == MISSING && winner == Winner::Authored {
                assert_eq!(source.column, Some(construct.yaml(MISSING_TARGET).1), "{shape}: {record:#?}");
            }
        }
    }
    if let Some(noun) = winner.noun() {
        let noun = noun.replace("SECTION", construct.key());
        assert!(record.message.contains(&noun), "{shape}: the message names the supplier `{noun}`: {record:#?}");
    }
    if code == SHAPE {
        let hint = record.hint.as_deref().unwrap_or_default();
        let own = format!("`{}: []`", construct.key());
        assert!(hint.contains(&own) && !hint.contains("::file"), "{shape}: the section's own edit: {record:#?}");
    }
}

/// A missing supplied target is located at its supplier, every route; the
/// same target written by the document is located at its value; fixing the
/// supplied value clears the finding.
#[test]
fn a_missing_section_target_cites_its_winning_supplier() {
    let repo = repository();
    for winner in WINNERS {
        for construct in CONSTRUCTS {
            for route in ROUTES {
                let shape = format!("{winner:?} × {construct:?} × {route:?}");
                let missing = case(&repo, winner, construct, json!(MISSING_TARGET));
                let record = finding(&repo, &missing, route).unwrap_or_else(|| panic!("{shape}: a missing target is reported"));
                assert_origin(&record, MISSING, winner, construct, route, &shape);

                // Fixing only the winning value clears the finding.
                if winner != Winner::StateUnderAuthored {
                    let fixed = case(&repo, winner, construct, json!(DISPLACED));
                    assert!(finding(&repo, &fixed, route).is_none(), "{shape}: fixing the winning value clears it");
                }

                // Without the supplier, the same missing target is the
                // document's, located at its authored value.
                if winner.supplied() {
                    let authored = case(&repo, Winner::Authored, construct, json!(MISSING_TARGET));
                    let record = finding(&repo, &authored, route).unwrap_or_else(|| panic!("{shape}: control"));
                    assert_origin(&record, MISSING, Winner::Authored, construct, route, &format!("{shape} (no supplier)"));
                }
            }
        }
    }
}

/// A `null` section is refused with the section's own code and hint: at the
/// key's line when the document wrote it, naming the supplier and no line
/// when a supplier did. The recovery allowance does not tolerate it.
#[test]
fn a_null_section_keeps_its_code_and_cites_its_winning_supplier() {
    let repo = repository();
    for winner in [Winner::Authored, Winner::SetOverride, Winner::NamedData, Winner::Setter] {
        assert!(winner == Winner::Authored || winner.supplies_null());
        for construct in [Construct::PrologueScalar, Construct::EpilogueScalar] {
            for route in ROUTES {
                let shape = format!("{winner:?} × {construct:?} × {route:?} (null)");
                let null = case(&repo, winner, construct, Value::Null);
                let record = finding(&repo, &null, route).unwrap_or_else(|| panic!("{shape}: a null section is refused"));
                assert_origin(&record, SHAPE, winner, construct, route, &shape);
            }
        }
    }
}

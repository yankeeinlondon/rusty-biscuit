use super::*;
use clap::Parser;
use darkmatter::markdown::Markdown;
use simplified_schema::yaml_documents::locating_problem;

#[derive(clap::Parser)]
struct Args {
    #[command(flatten)]
    shared: SharedComposeArgs,
}

#[test]
fn owner_and_body_keep_independent_problems_after_reconciliation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("seq.md");
    let text = "---\ncount: abc\nlim.it: 0\nlim: {it: 3}\nname: ''\nstate: ''\nwith:\n  name: ''\n  state: ''\n---\nBody.\n";
    let root = ResolvedCompositionSource {
        original_ref: "seq.md".into(),
        resolved_path: path.clone(),
        original_text: text.into(),
        markdown: Markdown::from(text),
    };
    let mut check = Check::new(Mode::Sequence, Args::parse_from(["check"]).shared, false);
    check.root = Some(root.clone());
    check.setters.insert("name".into(), Value::String(String::new()));
    check.setters.insert("state".into(), Value::String(String::new()));
    check.assigned_at_run.push("state".into());
    let subject = check.sink.register_subject(Subject::document("seq.md", None));
    let body_subject = check.sink.register_subject(Subject::document("body of seq.md", None));
    let task = check.root_probe_task(&root, body_subject);
    let make_problem = |key: &str, code| ValidationProblem {
        code,
        message: format!("invalid {key}"),
        ..locating_problem(&[key.into()])
    };
    let duplicate = make_problem("count", ValidationProblemCode::TypeMismatch);
    let failure = || CompositionError::SchemaValidation {
        source_path: path.clone(),
        message: "schema refused".into(),
        problems: vec!["/count".into(), "/lim.it".into(), "/name".into(), "/state".into()],
        violations: vec![
            duplicate.clone(),
            make_problem("lim.it", ValidationProblemCode::ConstraintViolation),
            make_problem("name", ValidationProblemCode::TypeMismatch),
            make_problem("state", ValidationProblemCode::TypeMismatch),
        ],
        failures: Vec::new(),
    };
    let owner = OwnerFailure {
        document: path.clone(), task: None,
        failure: CheckFailure { error: failure(), pending: None, finding: None },
    };
    let owner_id = check.push_owner_failure(subject, &owner, Trail::default(), &ChildGrammar::default(), &[&duplicate]).unwrap();
    check.covered_owner_schemas.push(CoveredOwnerSchema {
        occurrence: None, document: path.clone(), problems: vec![duplicate.clone()],
    });
    check.covered_body_owner = Some(0);
    assert!(check.report_repeated_body_schema(&task, &failure(), true));
    assert_eq!(check.owner_schema_fields[&owner_id], ["/lim.it", "/name", "/state"]);
    let with_subject = check.sink.register_subject(Subject::document("called body", None));
    let mut with_task = check.root_probe_task(&root, with_subject);
    with_task.with_evaluated.insert("name".into(), Value::String(String::new()));
    with_task.with_evaluated.insert("state".into(), Value::String(String::new()));
    with_task.with_evaluated.insert("count".into(), Value::String("abc".into()));
    with_task.with_source = Some((&path, vec![YamlPathSegment::Key("with".into())]));
    assert!(check.report_repeated_body_schema(&with_task, &failure(), true));
    // A `with:` entry supplies its key unless an invocation setter names it.
    let with_site = check.schema_problem_site(&path, &duplicate, Some(&with_task));
    assert!(matches!(with_site.supply, Some(darkmatter::markdown::compose::SupplySite::With)));
    let outranked = check.schema_problem_site(&path, &make_problem("name", ValidationProblemCode::TypeMismatch), Some(&with_task));
    assert!(matches!(outranked.supply, Some(darkmatter::markdown::compose::SupplySite::Setter)));
    // A setter's own event names the argument as written; a summary row
    // carries only `via` and `origin`.
    let site = check.schema_problem_site(&path, &make_problem("name", ValidationProblemCode::TypeMismatch), None);
    assert!(matches!(site.supply, Some(darkmatter::markdown::compose::SupplySite::Setter)));
    assert_eq!(site.setter.as_deref(), Some("name="));
    let report = check.sink.finish();
    assert_eq!(report.diagnostics().len(), 3);
    let mut suppliers = Vec::new();
    for record in report.diagnostics() {
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), "parameters/invalid-value");
        assert_eq!(event.facts().detail()["property"], "/lim.it");
        assert_eq!(event.facts().location.as_ref().unwrap().line.unwrap().get(), 3);
        let summaries = event.facts().detail()["validation_problems"].as_array().unwrap();
        assert_eq!(summaries.len(), 3);
        assert_eq!(summaries[0]["property"], "/lim.it");
        assert_eq!(summaries[0]["location"]["line"], 3);
        assert_eq!(summaries[1]["property"], "/name");
        assert_eq!(summaries[2]["property"], "/state");
        suppliers.extend(summaries[1..].iter().map(|problem| {
            (problem["via"].as_str().unwrap().to_owned(), problem["origin"].as_str().unwrap().to_owned(),
                problem["location"].get("line").and_then(Value::as_u64))
        }));
    }
    // `state` is in `assigned_at_run`: a lifecycle `set` wrote it, so the
    // document's author supplied it, not the caller's setter. The third
    // row's task also names both keys in `with:`, which the setters outrank.
    assert_eq!(suppliers, [
        ("setter".into(), "caller".into(), None), ("lifecycle_set".into(), "author".into(), None),
        ("setter".into(), "caller".into(), None), ("lifecycle_set".into(), "author".into(), None),
        ("setter".into(), "caller".into(), None), ("lifecycle_set".into(), "author".into(), None),
    ]);
}

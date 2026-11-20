use std::process::{Command, Stdio};

use super::{git::TestSigning, *};

const PLAN: &str = "---\nkind: plan\nphase: 1 # current\ntotal_phases: 2\n---\n\n# Plan\n\n- [ ] Work\n";
const SPEC: &str = "---\nstatus: planned\nimplemented: null\n---\n\n# Spec\n";
const AUTHOR: &str = "codex/gpt-6.2-sol";

struct Fixture {
    root: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let fixture = Self { root };
        fixture.git(&["init", "-q", "-b", "phase-fixture"]);
        let config = fixture.path(".git/config");
        let mut settings = fs::read_to_string(&config).unwrap();
        settings.push_str("[user]\n name = Phase Fixture\n email = phase@example.invalid\n");
        fs::write(config, settings).unwrap();
        fs::create_dir(fixture.path("feature path")).unwrap();
        fs::write(fixture.path("feature path/plan.md"), PLAN).unwrap();
        fs::write(fixture.path("feature path/spec.md"), SPEC).unwrap();
        fixture.git(&["add", "."]);
        fixture.git(&["commit", "-qm", "fixture baseline"]);
        fixture
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git").current_dir(self.root.path()).args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    fn session(&self, mode: Mode) -> Session {
        Session::open(self.root.path(), &Target {
            plan: "feature path/plan.md".into(),
            log: "feature path/implementation-log.md".into(),
            spec: None,
            mode,
        }).unwrap()
    }

    fn begin(&self, mode: Mode) -> (Session, Attempt) {
        let session = self.session(mode);
        let Begin::Attempt(id) = session.begin(1).unwrap() else { panic!("expected attempt") };
        (session, Attempt { phase: 1, id })
    }
}

fn completed(attempt: Attempt) -> Value {
    json!({
        "phase": attempt.phase, "id": attempt.id, "status": "complete",
        "checks": [{"command": "just test", "outcome": "passed", "evidence": "all tests passed"}]
    })
}

fn result(session: &Session, value: Value) {
    let path = session.log_path();
    Document::read(&path).unwrap().write(&path, &[("phase_result", Field::set(value))]).unwrap();
}

fn phase(session: &Session) -> Phase {
    let path = session.plan_path();
    Plan::read(&Document::read(&path).unwrap(), &path).unwrap().current
}

fn prepare(session: &Session, forward_plan: bool) -> Journal {
    let mut journal = Journal::load(&session.journal, &session.files).unwrap().unwrap();
    let path = session.plan_path();
    let plan = Document::read(&path).unwrap();
    let log_path = session.log_path();
    let log = Document::read(&log_path).unwrap();
    let spec = session.spec_path().filter(|_| journal.total == journal.attempt.phase);
    let spec_doc = spec.as_deref().map(Document::read).transpose().unwrap();
    let advance = Advance::new(&plan, &log, spec_doc.as_ref(), journal.attempt.phase + 1, AUTHOR.into());
    let signing = match &journal.state {
        State::Open { baseline: Some(baseline) } => Signing::Pending { index: baseline.index.clone() },
        State::Open { baseline: None } => Signing::Worktree,
        _ => panic!("expected open journal"),
    };
    log.write(&log_path, &advance.log_fields(&journal, true)).unwrap();
    if let Some((path, doc)) = spec.zip(spec_doc) {
        doc.write(&path, &advance.spec_fields(true).unwrap()).unwrap();
    }
    if forward_plan {
        plan.write(&path, &advance.plan_fields(&journal, true)).unwrap();
    }
    journal.state = State::Prepared { advance: Box::new(advance), signing };
    journal.save(&session.journal).unwrap();
    journal
}

fn error<T: fmt::Debug>(result: Result<T>, expected: &str) {
    let error = result.unwrap_err().to_string();
    assert!(error.contains(expected), "{error:?} does not contain {expected:?}");
}

#[test]
fn worktree_success_recompose_and_final_receipt_leave_git_untouched() {
    let fixture = Fixture::new();
    let head = fixture.git(&["rev-parse", "HEAD"]);
    let index = fs::read(fixture.path(".git/index")).unwrap();
    let (session, one) = fixture.begin(Mode::Worktree);
    assert_ne!(one.id.to_string(), "");
    let mut record = completed(one);
    record["checks"][0]["outcome"] = json!("scope-exempt");
    record["checks"][0]["scope"] = json!({"packages": [], "change_class": "docs"});
    result(&session, record);
    session.finish(one, AUTHOR.into(), Some("message alone is not authorization")).unwrap();
    assert_eq!(phase(&session), 2);
    let before = fs::read(&session.journal).unwrap();
    error(session.finish(one, AUTHOR.into(), None), "already closed");
    assert_eq!(fs::read(&session.journal).unwrap(), before);
    assert_eq!(session.begin(1).unwrap(), Begin::Recompose);
    assert_eq!(fs::read(&session.journal).unwrap(), before);

    let Begin::Attempt(id) = session.begin(2).unwrap() else { panic!("expected phase two") };
    let two = Attempt { phase: 2, id };
    let log = Document::read(&session.log_path()).unwrap();
    assert!(log.text.contains(&format!("### Phase 1 attempt {}", one.id)));
    assert!(log.text.contains("advance verified"));
    assert!(log.text.contains("scope-exempt"));
    assert!(!log.fields.contains_key("phase_result"));
    result(&session, completed(two));
    session.finish(two, AUTHOR.into(), None).unwrap();
    assert_eq!(session.begin(2).unwrap(), Begin::Complete);
    let plan = Document::read(&session.plan_path()).unwrap();
    let spec = Document::read(&session.spec_path().unwrap()).unwrap();
    assert_eq!(plan.fields["phase"], 3);
    assert_eq!(plan.fields["implemented"], true);
    assert_eq!(plan.fields["completed_phase"], 2);
    let log = Document::read(&session.log_path()).unwrap();
    assert_eq!(log.fields["implemented"], true);
    assert_eq!(log.fields["completed_phase"], 2);
    assert!(plan.text.contains("# current") && plan.text.contains("- [ ] Work"));
    assert_eq!(spec.fields["implemented"], true);
    assert_eq!(spec.fields["implemented_by"], AUTHOR);
    assert_eq!(fixture.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(fs::read(fixture.path(".git/index")).unwrap(), index);
}

#[test]
fn provider_exit_alone_blocker_and_stale_completion_never_advance() {
    let fixture = Fixture::new();
    let (session, old) = fixture.begin(Mode::Worktree);
    let initial_plan = fs::read(session.plan_path()).unwrap();
    let initial_head = session.git.head().unwrap();
    error(session.finish(old, AUTHOR.into(), None), "phase_result is missing");
    result(&session, json!({
        "phase": 1, "id": old.id, "status": "blocked", "reason": "test rig offline",
        "prerequisite": "bring back the runner", "completed_work": []
    }));
    error(session.finish(old, AUTHOR.into(), None), "test rig offline. Prerequisite: bring back the runner");
    let mut obsolete = completed(old);
    obsolete["checks"][0]["evidence"] = json!("line\n```\n### injected");
    result(&session, obsolete.clone());
    let Begin::Attempt(id) = session.begin(1).unwrap() else { panic!("expected retry") };
    assert_ne!(id, old.id);
    let log = Document::read(&session.log_path()).unwrap();
    assert!(!log.fields.contains_key("phase_result"));
    assert!(log.text.contains(r"line\n```\n### injected"));
    assert!(!log.text.contains("\n### injected"));
    let new = Attempt { phase: 1, id };
    result(&session, obsolete);
    error(session.finish(new, AUTHOR.into(), None), "phase_result.id is stale");
    error(session.finish(old, AUTHOR.into(), None), "does not match the active journal");
    assert_eq!(fs::read(session.plan_path()).unwrap(), initial_plan);
    assert_eq!(session.git.head().unwrap(), initial_head);
    assert_eq!(fixture.git(&["diff", "--cached", "--name-only"]), "");
}

#[test]
fn abandoned_worktree_journal_recovers_on_each_side_of_plan_replacement() {
    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Worktree);
    result(&session, completed(one));
    prepare(&session, false);
    let Begin::Attempt(id) = session.begin(1).unwrap() else { panic!("expected rolled-back retry") };
    let retry = Attempt { phase: 1, id };
    let log = Document::read(&session.log_path()).unwrap();
    assert_eq!(phase(&session), 1);
    assert!(!log.fields.contains_key("completed_phase"));
    assert!(log.text.contains("interrupted advance rolled back"));
    result(&session, completed(retry));
    prepare(&session, true);
    assert_eq!(session.begin(1).unwrap(), Begin::Recompose);
    assert_eq!(phase(&session), 2);
    error(session.finish(retry, AUTHOR.into(), None), "already closed");
    assert_eq!(fixture.git(&["diff", "--cached", "--name-only"]), "");
}

#[test]
fn denied_signing_restores_authored_values_and_retains_exact_retry_snapshot() {
    let fixture = Fixture::new();
    // Final phase also writes the spec, whose explicit null must be restored.
    fs::write(fixture.path("feature path/plan.md"), PLAN.replace("total_phases: 2", "total_phases: 1")).unwrap();
    fixture.git(&["commit", "-qam", "one phase"]);
    let index = fs::read(fixture.path(".git/index")).unwrap();
    let (session, one) = fixture.begin(Mode::Commit);
    let head = session.git.head().unwrap();
    result(&session, completed(one));
    fs::write(fixture.path("phase output.txt"), "delivered work\n").unwrap();
    error(session.finish(one, AUTHOR.into(), None), "signed commit failed. Prerequisite");
    assert_eq!(session.git.head().unwrap(), head);
    assert_eq!(phase(&session), 1);
    assert_eq!(fs::read(fixture.path(".git/index")).unwrap(), index);
    assert_eq!(fs::read_to_string(fixture.path("phase output.txt")).unwrap(), "delivered work\n");
    let spec = Document::read(&session.spec_path().unwrap()).unwrap();
    let log = Document::read(&session.log_path()).unwrap();
    assert_eq!(spec.fields.get("implemented"), Some(&Value::Null));
    assert!(!spec.fields.contains_key("implemented_by"));
    assert!(!log.fields.contains_key("completed_phase"));
    assert_eq!(log.fields["phase_result"], completed(one));
    fs::write(fixture.path("phase output.txt"), "unrelated edit\n").unwrap();
    error(session.begin(1), "retained phase work changed");
    fs::write(fixture.path("phase output.txt"), "delivered work\n").unwrap();
    let Begin::Attempt(id) = session.begin(1).unwrap() else { panic!("expected signed retry") };
    assert_ne!(id, one.id);
    let log = Document::read(&session.log_path()).unwrap();
    assert!(log.text.contains("signed commit failed"));
    assert!(!log.fields.contains_key("phase_result"));
}

#[test]
fn signed_success_uses_one_commit_and_synchronizes_the_index() {
    let fixture = Fixture::new();
    let (mut session, one) = fixture.begin(Mode::Commit);
    session.git.test_signing = TestSigning::Accept;
    let original = session.git.head().unwrap();
    result(&session, completed(one));
    let message = r#"phase done with spaces & $(literal) ' ""#;
    session.finish(one, AUTHOR.into(), Some(message)).unwrap();
    assert_eq!(fixture.git(&["rev-parse", "HEAD^"]).trim(), original.id);
    assert_eq!(fixture.git(&["log", "-1", "--format=%s"]).trim(), message);
    assert_eq!(fixture.git(&["status", "--porcelain"]), "");
    assert_eq!(phase(&session), 2);
    error(session.finish(one, AUTHOR.into(), None), "already closed");
    assert_eq!(fixture.git(&["rev-list", "--count", "HEAD"]).trim(), "2");
}

#[test]
fn signed_precommit_recovery_rolls_back_with_old_or_new_pointer() {
    for forward in [false, true] {
        let fixture = Fixture::new();
        let (session, one) = fixture.begin(Mode::Commit);
        let original = session.git.head().unwrap();
        result(&session, completed(one));
        prepare(&session, forward);
        let before = fs::read(&session.journal).unwrap();
        drop(session);
        let wrong_mode = fixture.session(Mode::Worktree);
        error(wrong_mode.begin(1), "requires the journal's original mode");
        assert_eq!(fs::read(&wrong_mode.journal).unwrap(), before);
        drop(wrong_mode);
        let session = fixture.session(Mode::Commit);
        let Begin::Attempt(id) = session.begin(1).unwrap() else { panic!("expected retry") };
        assert_ne!(id, one.id);
        assert_eq!(phase(&session), 1);
        assert_eq!(session.git.head().unwrap(), original);
        assert_eq!(fixture.git(&["diff", "--cached", "--name-only"]), "");
    }
}

fn leave_prepared_commit(session: &Session) {
    let mut journal = Journal::load(&session.journal, &session.files).unwrap().unwrap();
    let temp = tempfile::tempdir_in(&session.git.dir).unwrap();
    let private_index = temp.path().join("index");
    let staged = session.git.stage(&private_index).unwrap();
    let State::Prepared { signing, .. } = &mut journal.state else { panic!("expected prepared journal") };
    let Signing::Pending { index } = signing.clone() else { panic!("expected signed intent") };
    *signing = Signing::Staged { index, staged };
    journal.save(&session.journal).unwrap();
    assert!(session.git.sign(&private_index, "interrupted signed phase").unwrap());
}

#[test]
fn signed_head_reconciles_without_resigning_and_restores_runner_fields() {
    let fixture = Fixture::new();
    let (mut session, one) = fixture.begin(Mode::Commit);
    session.git.test_signing = TestSigning::Accept;
    result(&session, completed(one));
    prepare(&session, true);
    leave_prepared_commit(&session);
    let head = session.git.head().unwrap();
    fs::write(session.plan_path(), PLAN).unwrap();
    assert_eq!(session.begin(1).unwrap(), Begin::Recompose);
    assert_eq!(phase(&session), 2);
    assert_eq!(session.git.head().unwrap(), head);
    assert_eq!(fixture.git(&["status", "--porcelain"]), "");
}

#[test]
fn unrelated_head_or_pointer_and_concurrent_index_are_refused() {
    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Commit);
    result(&session, completed(one));
    fs::write(fixture.path("external.txt"), "outside edit").unwrap();
    fixture.git(&["add", "external.txt"]);
    error(session.finish(one, AUTHOR.into(), None), "clean Git index");
    fixture.git(&["commit", "-qm", "unrelated"]);
    error(session.finish(one, AUTHOR.into(), None), "HEAD changed");
    assert_eq!(phase(&session), 1);

    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Commit);
    result(&session, completed(one));
    prepare(&session, true);
    let pending = fs::read(&session.journal).unwrap();
    fixture.git(&["commit", "--allow-empty", "-qm", "unrelated"]);
    error(session.begin(1), "HEAD changed outside");
    assert_eq!(fs::read(&session.journal).unwrap(), pending);
    assert_eq!(phase(&session), 2);

    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Worktree);
    result(&session, completed(one));
    prepare(&session, false);
    fs::write(session.plan_path(), PLAN.replace("phase: 1", "phase: 3")).unwrap();
    error(session.begin(1), "unexplained phase");
    assert_eq!(phase(&session), 3);
}

#[test]
fn result_field_matrix_refuses_before_writing_runner_fields() {
    use serde_json::json;

    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Worktree);
    let plan = fs::read(session.plan_path()).unwrap();
    let journal = fs::read(&session.journal).unwrap();
    let base = completed(one);
    let mut exempt = base.clone();
    exempt["checks"][0]["outcome"] = json!("scope-exempt");
    exempt["checks"][0]["scope"] = json!({"packages": [], "change_class": "docs"});
    let blocked = json!({
        "phase": 1, "id": one.id, "status": "blocked",
        "reason": "unavailable", "prerequisite": "restore access", "completed_work": ["draft"]
    });
    let rows = [
        (&base, "", Some(Value::Null), "phase_result must be a mapping"),
        (&base, "", Some(json!([])), "phase_result must be a mapping"),
        (&base, "/phase", None, "phase_result.phase"),
        (&base, "/phase", Some(json!(1.5)), "phase_result.phase"),
        (&base, "/phase", Some(json!("1")), "phase_result.phase"),
        (&base, "/phase", Some(json!(0)), "phase_result.phase"),
        (&base, "/phase", Some(json!(-1)), "phase_result.phase"),
        (&base, "/id", None, "phase_result.id"),
        (&base, "/id", Some(json!(null)), "phase_result.id"),
        (&base, "/id", Some(json!(7)), "phase_result.id"),
        (&base, "/id", Some(json!("")), "phase_result.id"),
        (&base, "/id", Some(json!("A220A929-2CF5-4D4F-A527-A558508A0D03")), "phase_result.id"),
        (&base, "/id", Some(json!("a220a929-2cf5-1d4f-a527-a558508a0d03")), "phase_result.id"),
        (&base, "/status", Some(json!("failed")), "phase_result.status"),
        (&base, "/extra", Some(json!(false)), "phase_result.extra"),
        (&base, "/checks", None, "phase_result.checks"),
        (&base, "/checks", Some(json!(null)), "phase_result.checks"),
        (&base, "/checks", Some(json!(4)), "phase_result.checks"),
        (&base, "/checks", Some(json!([])), "phase_result.checks"),
        (&base, "/checks", Some(json!([2])), "phase_result.checks[0]"),
        (&base, "/checks", Some(json!([base["checks"][0], false])), "phase_result.checks[1]"),
        (&base, "/checks/0/command", None, "checks[0].command"),
        (&base, "/checks/0/command", Some(json!(null)), "checks[0].command"),
        (&base, "/checks/0/command", Some(json!(12)), "checks[0].command"),
        (&base, "/checks/0/command", Some(json!("")), "checks[0].command"),
        (&base, "/checks/0/evidence", Some(json!("  ")), "checks[0].evidence"),
        (&base, "/checks/0/outcome", Some(json!("failed")), "checks[0].outcome"),
        (&base, "/checks/0/scope", Some(json!({})), "checks[0].scope"),
        (&exempt, "/checks/0/scope", None, "checks[0].scope"),
        (&exempt, "/checks/0/scope", Some(json!(null)), "checks[0].scope"),
        (&exempt, "/checks/0/scope/packages", Some(json!(["claudine-cli"])), "scope.packages"),
        (&exempt, "/checks/0/scope/packages", Some(json!({})), "scope.packages"),
        (&exempt, "/checks/0/scope/change_class", Some(json!(false)), "scope.change_class"),
        (&blocked, "/reason", None, "phase_result.reason"),
        (&blocked, "/prerequisite", Some(json!(null)), "phase_result.prerequisite"),
        (&blocked, "/completed_work", None, "phase_result.completed_work"),
        (&blocked, "/completed_work", Some(json!(null)), "phase_result.completed_work"),
        (&blocked, "/completed_work", Some(json!({})), "phase_result.completed_work"),
        (&blocked, "/completed_work", Some(json!([false])), "phase_result.completed_work[0]"),
        (&blocked, "/completed_work", Some(json!(["draft", 4])), "phase_result.completed_work[1]"),
    ];
    for (source, pointer, edit, expected) in rows {
        let mut value = source.clone();
        if let Some((parent, key)) = pointer.rsplit_once('/') {
            let object = value.pointer_mut(parent).unwrap().as_object_mut().unwrap();
            if let Some(edit) = edit {
                object.insert(key.into(), edit);
            } else {
                object.remove(key);
            }
        } else {
            value = edit.unwrap();
        }
        result(&session, value);
        error(session.finish(one, AUTHOR.into(), None), expected);
        assert_eq!(fs::read(session.plan_path()).unwrap(), plan);
        assert_eq!(fs::read(&session.journal).unwrap(), journal);
    }
    result(&session, base);
    session.finish(one, AUTHOR.into(), None).unwrap();
}

#[test]
fn plan_and_markdown_loader_matrix_matches_native_fields_and_legacy_defaults() {
    let fixture = Fixture::new();
    let session = fixture.session(Mode::Worktree);
    let rows = [
        ("phase: 1 # current", "phase: 1\nphase: 2", "invalid YAML"),
        ("phase: 1 # current", "phase: [", "invalid YAML"),
        ("phase: 1 # current", "phase:", "phase must be a positive integer"),
        ("phase: 1 # current", "phase: null\nstart_phase: 1", "phase must be"),
        ("phase: 1 # current", "phase: '1'\nstart_phase: 1", "phase must be"),
        ("phase: 1 # current", "phase: 4", "within 1 through"),
        ("phase: 1 # current", "phase: -1", "phase must be"),
        ("total_phases: 2", "total_phases: []\nphases: 2", "total_phases must be"),
        ("total_phases: 2", "total_phases: null\nphases: 2", "total_phases must be"),
        ("total_phases: 2", "total_phases: '2'\nphases: 2", "total_phases must be"),
        ("total_phases: 2", "total_phases: 4294967295", "within 1 through"),
        ("total_phases: 2", "", "missing total_phases"),
        ("\n---\n\n#", "\n\n#", "closed frontmatter at line 1"),
        ("\n---\n\n#", "\n...\ntrailing tokens\n---\n\n#", "invalid YAML"),
        ("\n---\n\n#", "\n...\n%YAML 1.2\n---\n\n#", "invalid YAML"),
    ];
    for (old, new, expected) in rows {
        fs::write(session.plan_path(), PLAN.replace(old, new)).unwrap();
        error(session.begin(1), expected);
        assert!(!session.journal.exists());
        assert!(!session.log_path().exists());
    }
    fs::write(session.plan_path(), PLAN.replace("phase: 1 # current", "start_phase: 2")
        .replace("total_phases: 2", "phases: 2")).unwrap();
    assert_eq!(session.begin(1).unwrap(), Begin::Recompose);
    fs::write(session.plan_path(), PLAN.replace("phase: 1 # current", "phase: 3")).unwrap();
    assert_eq!(session.begin(1).unwrap(), Begin::Complete);
    fs::write(session.log_path(), "").unwrap();
    fs::write(session.plan_path(), PLAN.replace("phase: 1 # current", "")).unwrap();
    assert!(matches!(session.begin(1).unwrap(), Begin::Attempt(_)));
}

#[test]
fn nested_yaml_duplicate_on_finish_leaves_original_attempt_open() {
    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Worktree);
    let log_path = session.log_path();
    let doc = Document::read(&log_path).unwrap();
    let updated = doc.edit(&log_path, &[("phase_result", Field::set(completed(one)))]).unwrap();
    fs::write(&log_path, updated.replace("status: complete", "status: complete\n  status: blocked")).unwrap();
    let before = fs::read(&session.journal).unwrap();
    error(session.finish(one, AUTHOR.into(), None), "invalid YAML frontmatter at line");
    assert_eq!(phase(&session), 1);
    assert_eq!(fs::read(&session.journal).unwrap(), before);
    fs::write(log_path, updated).unwrap();
    session.finish(one, AUTHOR.into(), None).unwrap();
}

#[test]
fn journal_json_matrix_rejects_ambiguity_without_advancing_or_replacing() {
    let fixture = Fixture::new();
    let (session, one) = fixture.begin(Mode::Worktree);
    result(&session, completed(one));
    prepare(&session, false);
    let valid = fs::read_to_string(&session.journal).unwrap();
    let mut rows = vec![
        ("null".into(), "invalid journal JSON"),
        ("[]".into(), "invalid journal JSON"),
        (format!("{valid} {{}}"), "invalid journal JSON"),
        (format!("//comment\n{valid}"), "invalid journal JSON"),
        (format!("{},}}", valid.trim_end_matches('}')), "invalid journal JSON"),
        (valid.replacen('{', "{\"version\":1,", 1), "invalid journal JSON"),
        (valid.replace("\"phase\": 1", "\"phase\": 1, \"phase\": 1"), "invalid journal JSON"),
        (valid.replace("\"version\": 1", "\"version\": 2"), "unsupported journal version"),
        (valid.replace("\"mode\": \"worktree\"", "\"mode\": \"bad\""), "invalid journal JSON"),
        (valid.replace("\"next\": 2", "\"next\": 3"), "incompatible"),
        (valid.replace("\"author\":", "\"unexpected\":"), "invalid journal JSON"),
        (valid.replace("feature path/implementation-log.md", "somewhere/else.md"), "path does not match"),
        (valid.replace("\"value\": 1", "\"value\": {\"repeat\":1,\"repeat\":2}"), "invalid journal JSON"),
    ];
    for (input, expected) in rows.drain(..) {
        assert_ne!(input, valid);
        fs::write(&session.journal, &input).unwrap();
        error(session.begin(1), expected);
        assert_eq!(fs::read_to_string(&session.journal).unwrap(), input);
        assert_eq!(phase(&session), 1);
    }
    fs::write(&session.journal, [0xff]).unwrap();
    error(session.begin(1), "invalid journal JSON");
    fs::write(&session.journal, valid).unwrap();
    assert!(matches!(session.begin(1).unwrap(), Begin::Attempt(_)));
    let round_trip = fs::read(&session.journal).unwrap();
    let parsed = Journal::load(&session.journal, &session.files).unwrap().unwrap();
    parsed.save(&session.journal).unwrap();
    assert_eq!(fs::read(&session.journal).unwrap(), round_trip);
}

#[test]
fn active_lock_and_outside_paths_refuse_without_opening_an_attempt() {
    let fixture = Fixture::new();
    let session = fixture.session(Mode::Worktree);
    let mut target = Target {
        plan: session.plan_path(), log: session.log_path(), spec: None, mode: Mode::Worktree,
    };
    let outside = tempfile::tempdir().unwrap();
    target.log = outside.path().join("implementation-log.md");
    let result = Session::open(fixture.root.path(), &target);
    assert!(result.err().unwrap().to_string().contains("inside the active Git worktree"));
    target.log = session.log_path();
    let result = Session::open(fixture.root.path(), &target);
    assert!(result.err().unwrap().to_string().contains("phase lock"));
    assert!(!session.log_path().exists());
}

#[test]
fn linked_worktree_keeps_its_attempt_journal_and_advance_local() {
    let fixture = Fixture::new();
    let linked = tempfile::tempdir().unwrap();
    fixture.git(&["worktree", "add", "--quiet", "-b", "phase-linked", linked.path().to_str().unwrap()]);
    let target = Target {
        plan: "feature path/plan.md".into(),
        log: "feature path/implementation-log.md".into(),
        spec: None,
        mode: Mode::Worktree,
    };
    let session = Session::open(linked.path(), &target).unwrap();
    let primary = fixture.session(Mode::Worktree);
    assert_ne!(session.git.dir, primary.git.dir);
    assert_eq!(session.git.common_dir, primary.git.dir);
    let Begin::Attempt(id) = session.begin(1).unwrap() else { panic!("expected linked attempt") };
    let one = Attempt { phase: 1, id };
    result(&session, completed(one));
    session.finish(one, AUTHOR.into(), None).unwrap();
    assert_eq!(phase(&session), 2);
    assert_eq!(phase(&primary), 1);
    assert!(!primary.journal.exists());
    assert!(!primary.log_path().exists());
    assert_eq!(fixture.git(&["status", "--porcelain"]), "");
}

#[test]
fn signed_begin_refuses_git_flags_that_hide_dirty_paths() {
    let fixture = Fixture::new();
    let path = "feature path/spec.md";
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        fixture.git(&["update-index", flag, "--", path]);
        fs::write(fixture.path(path), SPEC.replace("planned", "unrelated change")).unwrap();
        assert_eq!(fixture.git(&["status", "--porcelain"]), "");
        let session = fixture.session(Mode::Commit);
        error(session.begin(1), "index flags hide worktree paths");
        assert!(!session.journal.exists());
        assert!(!session.log_path().exists());
        drop(session);
        fs::write(fixture.path(path), SPEC).unwrap();
        fixture.git(&["update-index", &flag.replacen("--", "--no-", 1), "--", path]);
    }
}

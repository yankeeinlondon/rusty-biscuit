//! The passive preview (`--dry-run --json`), a real run's pre-flight, and
//! execution build the same inputs for a sequence's prompt task: they agree
//! on the verdict and on which value won. A value only a later row writes is
//! left for the task's own turn, where it is judged.
//!
//! The sequence is in the fixture root and the task's document in `tasks/`,
//! so a relative value shows which file's directory it resolved against.

use std::fs;

use serde_json::Value;

use crate::common::{CliProcessFixture, write_shell_permissions};

const ARGS: [&str; 2] = ["sequence", "root.yaml"];

fn stage(name: &str, root: &str, document: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fixture.install_echo();
    fixture.seed_user_config();
    write_shell_permissions(fixture.home(), "prefix echo");
    fs::create_dir_all(fixture.cwd().join("tasks")).unwrap();
    for (path, text) in [("root.yaml", root), ("tasks/t.md", document), ("good.md", "ROOT GOOD\n"), ("tasks/good.md", "TASK GOOD\n")] {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

/// A root whose one prompt task calls `tasks/t.md`. `authored` is the root's
/// own frontmatter lines and `with` the task's `with:` block.
fn root(authored: &str, with: &str) -> String {
    format!("kind: sequence\nagent: goose\n{authored}sequence:\n  - name: one\n    prompt: ./tasks/t.md\n{with}")
}

/// A root whose second row writes `rank` before the prompt task's turn.
/// `RAN-FIRST` on stdout shows the run passed its pre-flight.
fn writing_root(authored: &str, written: &str) -> String {
    format!(
        "kind: sequence\nagent: goose\n{authored}sequence:\n  - {{ name: first, shell: echo RAN-FIRST }}\n  - {{ name: change, side_effect: {{ set: {{ rank: {written} }} }} }}\n  - name: one\n    prompt: ./tasks/t.md\n"
    )
}

fn document(frontmatter: &str, body: &str) -> String {
    format!("---\nagent: goose\n{frontmatter}---\n\n{body}\n")
}

struct Dry {
    code: Option<i32>,
    rows: Vec<Value>,
    errors: Vec<Value>,
    text: String,
}

impl Dry {
    /// Whether the preview left a check of task `label` for the real run.
    fn deferred_at(&self, label: &str) -> bool {
        self.rows.iter().any(|row| row["code"] == "dm.check.not_checked" && row["trail"][0]["label"] == label)
    }
}

fn dry(fixture: &CliProcessFixture) -> Dry {
    let dir = fixture.cwd().join("dry-launches");
    let output = fixture.command().env("FAKE_DIR", &dir).args(ARGS).args(["--dry-run", "--json"]).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|err| panic!("{err}: {text}"));
    let rows = report["diagnostics"].as_array().unwrap().clone();
    let errors = rows.iter().filter(|row| row["severity"] == "error").cloned().collect();
    assert!(!dir.exists(), "a dry run launched a provider: {text}");
    Dry { code: output.status.code(), rows, errors, text }
}

struct Live {
    code: Option<i32>,
    words: String,
    prompts: Vec<String>,
}

fn live(fixture: &CliProcessFixture) -> Live {
    let dir = fixture.cwd().join("launches");
    let output = fixture.command().env("FAKE_DIR", &dir).env("FAKE_PLAN", "").args(ARGS).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let words = text.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let prompts = (1..).map_while(|n| fs::read_to_string(dir.join(format!("launch-{n}.txt"))).ok()).collect();
    Live { code: output.status.code(), words, prompts }
}

/// Both runs are clean and the one launched prompt holds `expected` and not
/// `rejected`, the text the losing value would have composed.
fn assert_clean(fixture: &CliProcessFixture, expected: &str, rejected: &str) -> (Dry, Live) {
    let dry = dry(fixture);
    assert_eq!((dry.code, dry.errors.len()), (Some(0), 0), "{}", dry.text);
    let live = live(fixture);
    assert_eq!(live.code, Some(0), "{}", live.words);
    let [prompt] = live.prompts.as_slice() else { panic!("{:?} {}", live.prompts, live.words) };
    assert!(prompt.contains(expected) && !prompt.contains(rejected), "{prompt}");
    (dry, live)
}

/// Both runs refuse with `code` before any launch. Returns the dry run's rows
/// carrying that code.
fn assert_refused(fixture: &CliProcessFixture, code: &str) -> Vec<Value> {
    let dry = dry(fixture);
    let rows: Vec<Value> = dry.errors.iter().filter(|row| row["code"] == code).cloned().collect();
    assert!(dry.code == Some(2) && !rows.is_empty(), "{}", dry.text);
    let live = live(fixture);
    assert!(live.code != Some(0) && live.prompts.is_empty(), "{:?} {}", live.prompts, live.words);
    assert!(live.words.contains(&format!("({code})")), "{}", live.words);
    assert!(!live.words.contains("RAN-FIRST"), "{}", live.words);
    rows
}

/// One generated test per case, so each stays within the Level 1 limit.
macro_rules! cases {
    ($check:ident: $($name:ident => ($($argument:expr),+)),+ $(,)?) => {
        $(#[test] fn $name() { $check($($argument),+); })+
    };
}

/// Whether `row` is located in the task's document, which declares the input.
fn in_document(row: &Value) -> bool {
    row["location"]["file"].as_str().is_some_and(|file| file.ends_with("t.md"))
}

/// `eager`, so the prompt's launch demands it on both runs.
const TOPIC: &str = "$schema:\n  topic: string(required; eager)\n";

#[test]
fn an_inherited_value_satisfies_the_documents_required_property() {
    let fixture = stage("agreement-required", &root("topic: auth\n", ""), &document(TOPIC, "Review {{ topic }}."));
    assert_clean(&fixture, "Review auth.", "{{");
}

#[test]
fn a_required_property_nothing_supplies_is_missing_on_both_runs() {
    let fixture = stage("agreement-required-missing", &root("", ""), &document(TOPIC, "Review {{ topic }}."));
    let rows = assert_refused(&fixture, "parameters/missing");
    assert!(rows.iter().all(|row| row["detail"]["property"] == "topic" && in_document(row)), "{rows:#?}");
}

const RANK: &str = "$schema:\n  rank: number(required)\n";
const BAD_RANK: &str = "rank: not-a-number\n";

#[test]
fn an_inherited_value_of_the_wrong_type_is_refused_on_both_runs() {
    let fixture = stage("agreement-wrong-type", &root(BAD_RANK, ""), &document(RANK, "Rank {{ rank }}."));
    let rows = assert_refused(&fixture, "parameters/invalid-type");
    assert!(rows.iter().all(|row| row["detail"]["property"] == "/rank" && row["detail"]["via"] == "parent" && in_document(row)), "{rows:#?}");
}

fn a_valid_winner_hides_the_inherited_wrong_type(authored: &str, with: &str, expected: &str) {
    let fixture = stage("agreement-wrong-type-outranked", &root(BAD_RANK, with), &document(&format!("{RANK}{authored}"), "Rank {{ rank }}."));
    assert_clean(&fixture, expected, "not-a-number");
}

cases!(a_valid_winner_hides_the_inherited_wrong_type:
    a_document_authored_value_outranks_an_inherited_wrong_type => ("rank: 3\n", "", "Rank 3."),
    a_with_value_outranks_an_inherited_wrong_type => ("", "    with:\n      rank: 4\n", "Rank 4."),
);

/// Only a value the document types as a file carries its writer's directory.
const FILE: &str = "$schema:\n  target: file\n";
const ABSENT: &str = "target: ./absent.md\n";
const GOOD: &str = "target: ./good.md\n";
const WITH_GOOD: &str = "    with:\n      target: ./good.md\n";

#[test]
fn an_inherited_missing_target_is_refused_on_both_runs() {
    let fixture = stage("agreement-reference-missing", &root(ABSENT, ""), &document(FILE, "::file {{ target }}"));
    let rows = assert_refused(&fixture, "transclude/missing-file");
    let resolved = biscuit_file::canonicalize_simplified(fixture.cwd()).unwrap().join("absent.md").to_string_lossy().replace('\\', "/");
    assert!(rows.iter().all(|row| row["detail"]["resolved"] == resolved.as_str() && in_document(row)), "{rows:#?}");
}

/// A value keeps the directory of the file that wrote it, so the composed
/// `good.md` names the winner's file.
fn the_winning_target_is_composed(sequence: &str, authored: &str, with: &str, expected: &str, rejected: &str) {
    let fixture = stage("agreement-reference", &root(sequence, with), &document(&format!("{FILE}{authored}"), "::file {{ target }}"));
    assert_clean(&fixture, expected, rejected);
}

cases!(the_winning_target_is_composed:
    an_inherited_target_resolves_beside_the_sequence => (GOOD, "", "", "ROOT GOOD", "TASK GOOD"),
    a_document_authored_target_outranks_an_inherited_missing_one => (ABSENT, GOOD, "", "TASK GOOD", "ROOT GOOD"),
    a_with_target_outranks_a_document_authored_missing_one => ("", ABSENT, WITH_GOOD, "ROOT GOOD", "TASK GOOD"),
);

/// A `::shell` directive refuses a value as its program, so the event names it.
const EVENT: &str = "start:\n  - shell: \"{{ runner }} --version\"\n";

/// Approval judges the command the winning value makes, and never the one a
/// losing value would have made.
fn the_winning_runner_is_approved(sequence: &str, authored: &str) {
    let fixture = stage("agreement-command", &root(sequence, ""), &document(&format!("{authored}{EVENT}"), "Task body."));
    assert_clean(&fixture, "Task body.", "mkfs");
}

cases!(the_winning_runner_is_approved:
    an_inherited_runner_is_approved => ("runner: echo\n", ""),
    a_document_authored_runner_outranks_an_inherited_blacklisted_one => ("runner: mkfs\n", "runner: echo\n"),
);

#[test]
fn a_document_authored_blacklisted_runner_outranks_an_inherited_approved_one() {
    let fixture = stage("agreement-command-refused", &root("runner: echo\n", ""), &document(&format!("runner: mkfs\n{EVENT}"), "Task body."));
    let rows = assert_refused(&fixture, "shell/not-approved/rejected");
    assert!(rows.iter().all(|row| row["detail"]["reason"] == "blacklisted"), "{rows:#?}");
}

#[test]
fn a_later_invalid_write_is_refused_at_the_tasks_turn() {
    let fixture = stage("agreement-later-write", &writing_root("rank: 1\n", "bad"), &document(RANK, "Rank {{ rank }}."));
    let dry = dry(&fixture);
    assert_eq!((dry.code, dry.errors.len()), (Some(0), 0), "{}", dry.text);
    assert!(dry.deferred_at("one"), "{}", dry.text);
    let live = live(&fixture);
    assert!(live.code != Some(0) && live.prompts.is_empty(), "{:?} {}", live.prompts, live.words);
    assert!(live.words.contains("RAN-FIRST"), "{}", live.words);
    assert!(live.words.contains("(parameters/invalid-type)") && live.words.contains("/rank"), "{}", live.words);
}

#[test]
fn a_later_valid_write_reaches_the_document_over_the_authored_value() {
    let fixture = stage("agreement-later-write-valid", &writing_root("rank: 1\n", "7"), &document(RANK, "Rank {{ rank }}."));
    let (dry, live) = assert_clean(&fixture, "Rank 7.", "Rank 1.");
    assert!(dry.deferred_at("one"), "{}", dry.text);
    assert!(live.words.contains("RAN-FIRST"), "{}", live.words);
}

/// With no value at check time, the input is left for the task's turn rather
/// than reported missing before the row that writes it has run.
#[test]
fn a_required_property_only_a_later_row_writes_is_deferred_to_its_turn() {
    let fixture = stage("agreement-later-write-only", &writing_root("", "2"), &document(RANK, "Rank {{ rank }}."));
    let (dry, live) = assert_clean(&fixture, "Rank 2.", "{{");
    assert!(dry.deferred_at("one"), "{}", dry.text);
    assert!(live.words.contains("RAN-FIRST"), "{}", live.words);
}

#[test]
fn a_dry_run_fires_no_lifecycle_event() {
    let sequence = root("topic: auth\nstart:\n  - shell: echo STARTED\n", "");
    let fixture = stage("agreement-passive", &sequence, &document(TOPIC, "Review {{ topic }}."));
    let (dry, live) = assert_clean(&fixture, "Review auth.", "{{");
    assert!(!dry.text.contains("STARTED"), "{}", dry.text);
    assert!(live.words.contains("STARTED"), "{}", live.words);
}

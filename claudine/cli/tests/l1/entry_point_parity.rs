//! The entry-point parity matrix's claudine-cli runner. Table 1's documents
//! run through Claudine composition (`claudine compose <document> --claude
//! --dry-run`, the passive check), launched from the fixture repository root. Table 2's values, from the repository
//! root and from the package, run through three entry points:
//!
//! - completion (`claudine __complete … compose <value> resolved=`): the value
//!   is the committed prompt, and the `resolved` suggestions name the target
//!   it resolved to;
//! - the prompt argument composed (`claudine compose <value> --dry-run`), the
//!   execution of the same value, which also compares a failure's class;
//! - a supplied schema `file` value (`claudine compose <document>
//!   target=<value> --dry-run`).
//!
//! Completion and the prompt argument run in their own fixture, whose every
//! target declares `$schema: { resolved: enum(t<N>) }` (`N` its index in
//! [`ParityFixture::targets`]), so completion names the file it resolved.
//! Composition and supplied values run in a fixture with plain targets.
//!
//! Glob rows: composition lists `::file-links` and `find_files()` and
//! validates `match()` for a frontmatter value (Table 1); completion offers a
//! `file(match(...))` property's candidates (`claudine __complete … compose
//! <prompt> spec=`) and a supplied `spec=<value>` is validated, from each
//! launch directory (Table 2). The chooser's walk is the binary's unit test
//! (`completion/schema_completion/parity_tests.rs`).
//!
//! Every spawn goes through `CliProcessFixture`, whose `home/` is the child's
//! `HOME` (`USERPROFILE` on Windows) and the fixture `HOME` of the matrix; the
//! binary captures that process as its request snapshot on every OS. The
//! matrix's configured extra `@` root is Claudine's own user prompt root
//! (`~/.claudine/prompts`), which the binary registers from that home.
//!
//! Every dry run chooses `--claude`, with a stub `claude` on the fixture
//! `PATH` that the check never runs, so a clean check exits 0 and its stdout
//! is the composed preview alone. A run that does not exit 0 is run again
//! with `--json`: a failure's class is read only from the first diagnostic's
//! typed `failure` field (`detail.failure`, or `detail.reference_details.failure`
//! outside the parameters family), never from message text.

#[path = "../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs"]
mod matrix;

use std::path::{Path, PathBuf};
use std::process::Output;

use biscuit_file::{ResolutionFailure, to_forward_slash_string};
use matrix::{
    Consumer, CrossRepositoryFixture, DocumentCell, EntryPoint, Expected, GlobConsumer, GlobDocumentCell, GlobValueCell,
    LAUNCH_MAGIC, Observed, Owner, ParityFixture, ParityReport, Row, SOURCE_MAGIC, ValueCell, rows_for,
};

use crate::common::{CliProcessFixture, strip_ansi};

/// The class named by a check diagnostic's `failure` field.
fn failure_class(name: &str) -> Option<ResolutionFailure> {
    match name {
        "invalid-reference" => Some(ResolutionFailure::InvalidReference),
        "missing-context" => Some(ResolutionFailure::MissingContext),
        "no-match" => Some(ResolutionFailure::NoMatch),
        "io" => Some(ResolutionFailure::Io),
        "unsupported-remote" => Some(ResolutionFailure::UnsupportedRemote),
        _ => None,
    }
}

/// An executable `claude` on the fixture's `PATH`: the check needs a chosen,
/// installed provider to report a clean preview, and never runs it.
fn install_claude_stub(cli: &CliProcessFixture) {
    let path = cli.bin_dir().join(format!("claude{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write the claude stub");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("make the stub executable");
    }
}

/// `claudine compose <document> <setters…> --claude --dry-run [extra…]` from
/// `launch`.
fn check(cli: &CliProcessFixture, launch: &Path, document: &std::ffi::OsStr, setters: &[String], extra: &[&str]) -> Output {
    cli.command_builder()
        // The launch directory decides relative and `@` resolution, which is
        // the subject.
        .ambient_context(launch)
        .build()
        .arg("compose")
        .arg(document)
        .args(setters)
        .args(["--claude", "--dry-run"])
        .args(extra)
        .output()
        .expect("run claudine compose --dry-run")
}

/// A dry run's composed preview on success, or else the failure class the
/// `--json` report's first diagnostic names.
fn checked_body(
    cli: &CliProcessFixture,
    launch: &Path,
    document: &std::ffi::OsStr,
    setters: &[String],
) -> Result<String, Observed> {
    let output = check(cli, launch, document, setters, &[]);
    if output.status.success() {
        return Ok(strip_ansi(&String::from_utf8_lossy(&output.stdout)));
    }
    let human = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let json = check(cli, launch, document, setters, &["--json"]);
    let report: serde_json::Value = match serde_json::from_slice(&json.stdout) {
        Ok(report) => report,
        Err(error) => return Err(Observed::Unexpected(format!("{}: no JSON report ({error}): {human}", json.status))),
    };
    let first = &report["diagnostics"][0];
    // The parameters templates carry the class as `detail.failure`; the
    // other reference families still carry it in `reference_details`.
    let failure = first["detail"]["failure"].as_str().or_else(|| first["detail"]["reference_details"]["failure"].as_str());
    match failure {
        Some(name) => Err(failure_class(name)
            .map_or_else(|| Observed::Unexpected(format!("unknown failure class {name:?}: {first}")), Observed::Failure)),
        None => Err(Observed::Unexpected(format!("{} without a failure class: {first}\n{human}", output.status))),
    }
}

/// The result of one dry run: the target its preview names, or its failure
/// class.
fn observe(fixture: &ParityFixture, consumer: Consumer, tree_root: &Path, checked: Result<String, Observed>) -> Observed {
    let body = match checked {
        Ok(body) => body,
        Err(observed) => return observed,
    };
    let body = body.as_str();
    let targets = match consumer {
        Consumer::SchemaFile => fixture.stored_value_targets(body, tree_root),
        Consumer::File | Consumer::Code | Consumer::TocLinking | Consumer::MarkdownLink => {
            fixture.marked_targets(body)
        }
    };
    match targets.as_slice() {
        [path] => Observed::File(path.clone()),
        _ => Observed::Unexpected(format!("{} targets in stdout {body:?}", targets.len())),
    }
}

/// The argument naming `document` from the repository root: relative inside
/// the repository, absolute outside it.
fn document_argument(fixture: &ParityFixture, document: &Path) -> String {
    match document.strip_prefix(fixture.repo()) {
        Ok(relative) => to_forward_slash_string(relative),
        Err(_) => document.to_string_lossy().into_owned(),
    }
}

fn compose(cli: &CliProcessFixture, fixture: &ParityFixture, cell: &DocumentCell) -> Observed {
    let document = fixture.write_document(cell);
    let checked = checked_body(cli, &fixture.repo(), document_argument(fixture, &document).as_ref(), &[]);
    observe(fixture, cell.consumer, &fixture.tree_root(cell), checked)
}

/// The document every Table 2 value is supplied to: one eager `file`
/// property, rendered as a `stored-value=` line.
fn value_document(fixture: &ParityFixture) -> PathBuf {
    fixture.repo().join("value-cell.md")
}

/// The schema property every completion-fixture target declares.
const RESOLVED_PROPERTY: &str = "resolved";

/// Gives every target of the completion fixture a `$schema` whose one enum
/// member names the target, keeping its `## TARGET <id>` body.
fn declare_target_schemas(fixture: &ParityFixture) {
    for (index, target) in fixture.targets().iter().enumerate() {
        let body = std::fs::read_to_string(target).expect("read a target");
        let declared = format!("---\n$schema:\n  {RESOLVED_PROPERTY}: enum(t{index})\n---\n\n{body}");
        std::fs::write(target, declared).expect("declare a target's schema");
    }
}

/// `claudine __complete` for `claudine compose <value> resolved=` from the
/// cell's launch directory. Completion names no failure class: no
/// suggestions is [`Observed::Unresolved`].
fn completion(cli: &CliProcessFixture, fixture: &ParityFixture, cell: &ValueCell) -> Observed {
    let value = fixture.value(cell);
    let setter = format!("{RESOLVED_PROPERTY}=");
    let output = cli
        .command_builder()
        .ambient_context(&fixture.launch_dir(cell.launch))
        .build()
        .args(["__complete", "--current", "3", "--", "claudine", "compose"])
        .arg(&value)
        .arg(&setter)
        .output()
        .expect("run claudine __complete");
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        return Observed::Unexpected(format!(
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let targets = fixture.targets();
    let mut named = Vec::new();
    for line in stdout.lines().filter(|line| !line.is_empty()) {
        let member = line
            .strip_prefix(setter.as_str())
            .map(|rest| rest.trim_matches('\''))
            .and_then(|member| member.strip_prefix('t'))
            .and_then(|index| index.parse::<usize>().ok())
            .and_then(|index| targets.get(index));
        match member {
            Some(target) => named.push(target.clone()),
            None => return Observed::Unexpected(format!("suggestion {line:?} names no target")),
        }
    }
    match named.as_slice() {
        [] => Observed::Unresolved,
        [path] => Observed::File(path.clone()),
        _ => Observed::Unexpected(format!("{} targets suggested: {stdout:?}", named.len())),
    }
}

/// `claudine compose <value> --dry-run` from the cell's launch directory: the
/// prompt argument completion resolves, composed.
fn prompt_argument(cli: &CliProcessFixture, fixture: &ParityFixture, cell: &ValueCell) -> Observed {
    let value = fixture.value(cell);
    let checked = checked_body(cli, &fixture.launch_dir(cell.launch), value.as_ref(), &[]);
    observe(fixture, Consumer::File, &fixture.repo(), checked)
}

/// `claudine compose <document> target=<value> --dry-run` from the cell's
/// launch directory.
fn supplied_value(cli: &CliProcessFixture, fixture: &ParityFixture, cell: &ValueCell) -> Observed {
    let value = fixture.value(cell);
    let checked = checked_body(
        cli,
        &fixture.launch_dir(cell.launch),
        value_document(fixture).as_os_str(),
        &[format!("target={value}")],
    );
    observe(fixture, Consumer::SchemaFile, &fixture.repo(), checked)
}

/// A failed run's output, for [`matrix::validation_verdicts`].
fn outcome(output: &Output) -> Result<(), String> {
    if output.status.success() {
        Ok(())
    } else {
        Err(strip_ansi(&format!(
            "{}{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        )))
    }
}

/// Maps `items` through `f` on one thread each, keeping their order. A cell's
/// candidates are independent process spawns, so they overlap.
fn spawn_each<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|scope| {
        let f = &f;
        let handles: Vec<_> = items.into_iter().map(|item| scope.spawn(move || f(item))).collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    })
}

/// `claudine compose <document> --dry-run` from the repository root.
fn dry_run(cli: &CliProcessFixture, fixture: &ParityFixture, document: &Path) -> Output {
    check(cli, &fixture.repo(), document_argument(fixture, document).as_ref(), &[], &[])
}

/// Composition of a Table 1 glob cell: the files `::file-links` or
/// `find_files()` lists, or each `match()` candidate's verdict.
fn compose_glob(cli: &CliProcessFixture, fixture: &ParityFixture, cell: &GlobDocumentCell) -> Observed {
    if cell.consumer == GlobConsumer::MatchValidation {
        let outcomes = fixture
            .glob_match_documents(cell)
            .into_iter()
            .map(|(candidate, document)| (candidate, outcome(&dry_run(cli, fixture, &document))))
            .collect();
        return matrix::validation_verdicts(outcomes);
    }
    let document = document_argument(fixture, &fixture.glob_document(cell));
    let body = match checked_body(cli, &fixture.repo(), document.as_ref(), &[]) {
        Ok(body) => body,
        Err(observed) => return observed,
    };
    let body = body.as_str();
    match cell.consumer {
        GlobConsumer::FileLinks => match fixture.file_links_listed(body) {
            files if files.is_empty() => Observed::Unexpected(format!("no `::file-links` tree in {body:?}")),
            files => Observed::FileSet(files),
        },
        GlobConsumer::FindFiles => fixture
            .find_files_listed(body)
            .map_or_else(|| Observed::Unexpected(format!("no `find_files()` line in {body:?}")), Observed::Files),
        GlobConsumer::MatchValidation | GlobConsumer::MatchCompletion => unreachable!("{cell:?} lists no files"),
    }
}

/// `claudine __complete … compose <prompt> spec=` from the cell's launch
/// directory: the files the candidates name, in order.
fn complete_glob(cli: &CliProcessFixture, fixture: &ParityFixture, cell: &GlobValueCell) -> Observed {
    let output = cli
        .command_builder()
        .ambient_context(&fixture.launch_dir(cell.launch))
        .build()
        .args(["__complete", "--current", "3", "--", "claudine", "compose"])
        .arg(fixture.glob_value_document(cell))
        .arg("spec=")
        .output()
        .expect("run claudine __complete");
    if !output.status.success() {
        return Observed::Unexpected(format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr)));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut files = Vec::new();
    for line in stdout.lines().filter(|line| !line.is_empty()) {
        match line.strip_prefix("spec='").and_then(|rest| rest.strip_suffix('\'')) {
            Some(value) => files.push(fixture.completion_path(value, cell.launch)),
            None => return Observed::Unexpected(format!("suggestion {line:?} is not a `spec` value")),
        }
    }
    if files.is_empty() { Observed::Unresolved } else { Observed::Files(files) }
}

/// `claudine compose <prompt> spec=<candidate> --dry-run` from the cell's
/// launch directory, for each candidate in `keep`.
fn supplied_glob_value(
    cli: &CliProcessFixture,
    fixture: &ParityFixture,
    cell: &GlobValueCell,
    keep: &[PathBuf],
) -> Observed {
    let prompt = fixture.glob_value_document(cell);
    let outcomes = fixture
        .glob_candidates()
        .into_iter()
        .filter(|candidate| keep.contains(candidate))
        .map(|candidate| {
            let setter = format!("spec={}", to_forward_slash_string(&candidate));
            let output = check(cli, &fixture.launch_dir(cell.launch), prompt.as_os_str(), &[setter], &[]);
            (candidate, outcome(&output))
        })
        .collect();
    matrix::validation_verdicts(outcomes)
}

/// The two fixtures the claudine-cli rows run in.
struct Fixtures {
    /// Plain targets: composition and supplied values.
    plain: (CliProcessFixture, ParityFixture),
    /// Targets that declare a `resolved` schema: completion and the prompt
    /// argument it round-trips through.
    declared: (CliProcessFixture, ParityFixture),
}

impl Fixtures {
    fn for_entry(&self, entry: EntryPoint) -> (&CliProcessFixture, &ParityFixture) {
        let (cli, fixture) = match entry {
            EntryPoint::ClaudineCompletion | EntryPoint::ClaudinePromptArgument => &self.declared,
            EntryPoint::ClaudineComposition
            | EntryPoint::ClaudineSuppliedValue
            | EntryPoint::ComposePipeline
            | EntryPoint::Preflight
            | EntryPoint::SchemaValidation
            | EntryPoint::MdCompose
            | EntryPoint::MdSchemaValidate
            | EntryPoint::MdArgument(_)
            | EntryPoint::DmlsDiagnostics
            | EntryPoint::DmlsDocumentLinks
            | EntryPoint::DmlsLinkGraph
            | EntryPoint::DmlsDefinition
            | EntryPoint::DmlsCodeActions
            | EntryPoint::ClaudineChooser => &self.plain,
        };
        (cli, fixture)
    }
}

fn run(fixtures: &Fixtures, row: &Row) -> (Expected, Observed) {
    let (cli, fixture) = fixtures.for_entry(row.entry());
    match row {
        Row::GlobDocument(cell) => {
            assert_eq!(cell.entry, EntryPoint::ClaudineComposition, "{row:?}");
            (fixture.expected_glob_document(cell), compose_glob(cli, fixture, cell))
        }
        Row::GlobValue(cell) => {
            let observed = match cell.entry {
                EntryPoint::ClaudineCompletion => complete_glob(cli, fixture, cell),
                EntryPoint::ClaudineSuppliedValue => supplied_glob_value(cli, fixture, cell, &fixture.glob_candidates()),
                other => unreachable!("{other:?} runs no claudine-cli glob value row"),
            };
            (fixture.expected_glob_value(cell), observed)
        }
        Row::Document(cell) => {
            let observed = match cell.entry {
                EntryPoint::ClaudineComposition => compose(cli, fixture, cell),
                EntryPoint::ClaudineCompletion
                | EntryPoint::ClaudinePromptArgument
                | EntryPoint::ClaudineSuppliedValue
                | EntryPoint::ComposePipeline
                | EntryPoint::Preflight
                | EntryPoint::SchemaValidation
                | EntryPoint::MdCompose
                | EntryPoint::MdSchemaValidate
                | EntryPoint::MdArgument(_)
                | EntryPoint::DmlsDiagnostics
                | EntryPoint::DmlsDocumentLinks
                | EntryPoint::DmlsLinkGraph
                | EntryPoint::DmlsDefinition
                | EntryPoint::DmlsCodeActions
                | EntryPoint::ClaudineChooser => unreachable!("{row:?} is not a claudine-cli document row"),
            };
            (fixture.expected_document(cell), observed)
        }
        Row::Value(cell) => {
            let observed = match cell.entry {
                EntryPoint::ClaudineCompletion => completion(cli, fixture, cell),
                EntryPoint::ClaudinePromptArgument => prompt_argument(cli, fixture, cell),
                EntryPoint::ClaudineSuppliedValue => supplied_value(cli, fixture, cell),
                EntryPoint::ClaudineComposition
                | EntryPoint::ComposePipeline
                | EntryPoint::Preflight
                | EntryPoint::SchemaValidation
                | EntryPoint::MdCompose
                | EntryPoint::MdSchemaValidate
                | EntryPoint::MdArgument(_)
                | EntryPoint::DmlsDiagnostics
                | EntryPoint::DmlsDocumentLinks
                | EntryPoint::DmlsLinkGraph
                | EntryPoint::DmlsDefinition
                | EntryPoint::DmlsCodeActions
                | EntryPoint::ClaudineChooser => unreachable!("{row:?} is not a claudine-cli value row"),
            };
            (fixture.expected_value(cell), observed)
        }
    }
}

fn fixtures() -> Fixtures {
    let plain_cli = CliProcessFixture::named("entry_point_parity");
    install_claude_stub(&plain_cli);
    let plain = ParityFixture::create(plain_cli.workspace_path());
    std::fs::write(value_document(&plain), Consumer::SchemaFile.document("placeholder"))
        .expect("write the value document");
    let declared_cli = CliProcessFixture::named("entry_point_parity_completion");
    install_claude_stub(&declared_cli);
    let declared = ParityFixture::create(declared_cli.workspace_path());
    declare_target_schemas(&declared);
    Fixtures { plain: (plain_cli, plain), declared: (declared_cli, declared) }
}

/// The rows that spawn once per glob candidate (9 spawns each, too many for a
/// shard): a supplied `match()` value, once per launch directory. Each runs
/// in [`CANDIDATE_PARTS`] dedicated tests.
fn is_candidate_sweep(row: &Row) -> bool {
    matches!(row, Row::GlobValue(cell) if cell.entry == EntryPoint::ClaudineSuppliedValue)
}

/// How many dedicated tests split each candidate-sweep row's candidates.
const CANDIDATE_PARTS: usize = 9;

/// The candidates of part `part`: every `CANDIDATE_PARTS`-th one.
fn candidate_part(candidates: Vec<PathBuf>, part: usize) -> Vec<PathBuf> {
    candidates.into_iter().enumerate().filter_map(|(i, c)| (i % CANDIDATE_PARTS == part).then_some(c)).collect()
}

/// Runs candidate-sweep row number `sweep` on part `part` of its candidates.
/// The expectation narrows to the same candidates, so across the parts every
/// candidate is checked against its own expected verdict: an admitted
/// candidate must be expected, and an expected one admitted.
fn run_candidate_part(sweep: usize, part: usize) {
    let fixtures = fixtures();
    let row = rows_for(Owner::ClaudineCli).into_iter().filter(is_candidate_sweep).nth(sweep).expect("a sweep row");
    let (cli, fixture) = fixtures.for_entry(row.entry());
    let Row::GlobValue(cell) = row else { unreachable!("{row:?} is not a candidate sweep") };
    fixture.write_glob_value_document(&cell);
    let keep = candidate_part(fixture.glob_candidates(), part);
    let observed = supplied_glob_value(cli, fixture, &cell, &keep);
    let verdict = match fixture.expected_glob_value(&cell) {
        // Nothing expected of this part: validation must admit nothing.
        Expected::Files(want) if !want.iter().any(|path| keep.contains(path)) => {
            (observed == Observed::Unresolved).then_some(()).ok_or_else(|| format!("expected nothing, got {observed:?}"))
        }
        Expected::Files(want) => {
            let want = want.into_iter().filter(|path| keep.contains(path)).collect();
            fixture.compare(&Expected::Files(want), &observed)
        }
        other => fixture.compare(&other, &observed),
    };
    assert!(verdict.is_ok(), "{row:?} part {part}: {}", verdict.unwrap_err());
}

/// Each ordinary row is independently scheduled; Nextest owns parallelism.
fn run_matrix_row(index: usize) {
    let fixtures = fixtures();
    let rows = [rows_for(Owner::ClaudineCli)
        .into_iter()
        .filter(|row| !is_candidate_sweep(row))
        .nth(index)
        .expect("a scheduled ordinary row")];

    for row in &rows {
        let (_, fixture) = fixtures.for_entry(row.entry());
        match row {
            Row::Document(cell) => {
                fixture.write_document(cell);
            }
            Row::Value(cell) => {
                fixture.value(cell);
            }
            Row::GlobDocument(cell) => match cell.consumer {
                GlobConsumer::MatchValidation => {
                    fixture.write_glob_match_documents(cell);
                }
                _ => {
                    fixture.write_glob_document(cell);
                }
            },
            Row::GlobValue(cell) => {
                fixture.write_glob_value_document(cell);
            }
        }
    }
    let results: Vec<(Row, Expected, Observed)> = rows
        .iter()
        .map(|row| {
            let (expected, observed) = run(&fixtures, row);
            (*row, expected, observed)
        })
        .collect();

    let mut report = ParityReport::new(Owner::ClaudineCli);
    for (row, expected, observed) in &results {
        let (_, fixture) = fixtures.for_entry(row.entry());
        report.record(fixture, row, expected, observed);
    }
    report.assert_cells_agree();
}

macro_rules! matrix_rows {
    ($($name:ident: $index:literal),+ $(,)?) => {
        const SCHEDULED_MATRIX_ROWS: &[usize] = &[$($index),+];

        $(
            #[test]
            fn $name() {
                let _ = include_str!("../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs");
                run_matrix_row($index);
            }
        )+
    };
}

matrix_rows! {
    claudine_entry_points_agree_on_every_reference: 0,
    claudine_entry_points_agree_on_every_reference_shard_1: 1,
    claudine_entry_points_agree_on_every_reference_shard_2: 2,
    claudine_entry_points_agree_on_every_reference_shard_3: 3,
    claudine_entry_points_agree_on_every_reference_shard_4: 4,
    claudine_entry_points_agree_on_every_reference_shard_5: 5,
    claudine_entry_points_agree_on_every_reference_shard_6: 6,
    claudine_entry_points_agree_on_every_reference_shard_7: 7,
    claudine_entry_points_agree_on_every_reference_shard_8: 8,
    claudine_entry_points_agree_on_every_reference_shard_9: 9,
    claudine_entry_points_agree_on_every_reference_shard_10: 10,
    claudine_entry_points_agree_on_every_reference_shard_11: 11,
    claudine_entry_points_agree_on_every_reference_shard_12: 12,
    claudine_entry_points_agree_on_every_reference_shard_13: 13,
    claudine_entry_points_agree_on_every_reference_shard_14: 14,
    claudine_entry_points_agree_on_every_reference_shard_15: 15,
    claudine_entry_points_agree_on_every_reference_shard_16: 16,
    claudine_entry_points_agree_on_every_reference_shard_17: 17,
    claudine_entry_points_agree_on_every_reference_shard_18: 18,
    claudine_entry_points_agree_on_every_reference_shard_19: 19,
    claudine_entry_points_agree_on_every_reference_shard_20: 20,
    claudine_entry_points_agree_on_every_reference_shard_21: 21,
    claudine_entry_points_agree_on_every_reference_shard_22: 22,
    claudine_entry_points_agree_on_every_reference_shard_23: 23,
    claudine_entry_points_agree_on_every_reference_shard_24: 24,
    claudine_entry_points_agree_on_every_reference_shard_25: 25,
    claudine_entry_points_agree_on_every_reference_shard_26: 26,
    claudine_entry_points_agree_on_every_reference_shard_27: 27,
    claudine_entry_points_agree_on_every_reference_shard_28: 28,
    claudine_entry_points_agree_on_every_reference_shard_29: 29,
    claudine_entry_points_agree_on_every_reference_shard_30: 30,
    claudine_entry_points_agree_on_every_reference_shard_31: 31,
    claudine_entry_points_agree_on_every_reference_shard_32: 32,
    claudine_entry_points_agree_on_every_reference_shard_33: 33,
    claudine_entry_points_agree_on_every_reference_shard_34: 34,
    claudine_entry_points_agree_on_every_reference_shard_35: 35,
    claudine_entry_points_agree_on_every_reference_shard_36: 36,
    claudine_entry_points_agree_on_every_reference_shard_37: 37,
    claudine_entry_points_agree_on_every_reference_shard_38: 38,
    claudine_entry_points_agree_on_every_reference_shard_39: 39,
    claudine_entry_points_agree_on_every_reference_shard_40: 40,
    claudine_entry_points_agree_on_every_reference_shard_41: 41,
    claudine_entry_points_agree_on_every_reference_shard_42: 42,
    claudine_entry_points_agree_on_every_reference_shard_43: 43,
    claudine_entry_points_agree_on_every_reference_shard_44: 44,
    claudine_entry_points_agree_on_every_reference_shard_45: 45,
    claudine_entry_points_agree_on_every_reference_shard_46: 46,
    claudine_entry_points_agree_on_every_reference_shard_47: 47,
    claudine_entry_points_agree_on_every_reference_shard_48: 48,
    claudine_entry_points_agree_on_every_reference_shard_49: 49,
    claudine_entry_points_agree_on_every_reference_shard_50: 50,
    claudine_entry_points_agree_on_every_reference_shard_51: 51,
    claudine_entry_points_agree_on_every_reference_shard_52: 52,
}

macro_rules! candidate_rows {
    ($($name:ident: ($sweep:literal, $part:literal)),+ $(,)?) => {
        const SCHEDULED_CANDIDATE_ROWS: &[(usize, usize)] = &[$(($sweep, $part)),+];

        $(
            #[test]
            fn $name() {
                let _ = include_str!("../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs");
                run_candidate_part($sweep, $part);
            }
        )+
    };
}

candidate_rows! {
    supplied_match_validation_row_0_candidates_part_0: (0, 0),
    supplied_match_validation_row_0_candidates_part_1: (0, 1),
    supplied_match_validation_row_0_candidates_part_2: (0, 2),
    supplied_match_validation_row_0_candidates_part_3: (0, 3),
    supplied_match_validation_row_0_candidates_part_4: (0, 4),
    supplied_match_validation_row_0_candidates_part_5: (0, 5),
    supplied_match_validation_row_0_candidates_part_6: (0, 6),
    supplied_match_validation_row_0_candidates_part_7: (0, 7),
    supplied_match_validation_row_0_candidates_part_8: (0, 8),
    supplied_match_validation_row_1_candidates_part_0: (1, 0),
    supplied_match_validation_row_1_candidates_part_1: (1, 1),
    supplied_match_validation_row_1_candidates_part_2: (1, 2),
    supplied_match_validation_row_1_candidates_part_3: (1, 3),
    supplied_match_validation_row_1_candidates_part_4: (1, 4),
    supplied_match_validation_row_1_candidates_part_5: (1, 5),
    supplied_match_validation_row_1_candidates_part_6: (1, 6),
    supplied_match_validation_row_1_candidates_part_7: (1, 7),
    supplied_match_validation_row_1_candidates_part_8: (1, 8),
}

#[test]
fn every_matrix_row_is_scheduled_once_and_every_entry_point_has_rows() {
    let _ = include_str!("../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs");
    let rows: Vec<Row> = rows_for(Owner::ClaudineCli).into_iter().filter(|row| !is_candidate_sweep(row)).collect();
    let expected: Vec<usize> = (0..rows.len()).collect();
    assert_eq!(SCHEDULED_MATRIX_ROWS, expected, "schedule every ordinary row exactly once");
    for entry in EntryPoint::ALL.into_iter().filter(|entry| entry.owner() == Owner::ClaudineCli) {
        assert!(rows.iter().any(|row| row.entry() == entry), "{entry:?} has no ordinary row");
    }
}

/// The parts of [`candidate_part`] cover every glob candidate exactly once, and
/// the matrix has exactly the two candidate-sweep rows the tests above split.
#[test]
fn candidate_parts_cover_every_glob_candidate_once() {
    // The coupling CI's test-input index reads (see the module docs of the
    // shared file); the `#[path]` include alone is not counted.
    let _ = include_str!("../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs");
    let all: Vec<PathBuf> = matrix::GLOB_FILES.iter().map(PathBuf::from).collect();
    let mut union: Vec<PathBuf> = (0..CANDIDATE_PARTS).flat_map(|part| candidate_part(all.clone(), part)).collect();
    union.sort();
    let mut want = all;
    want.sort();
    assert_eq!(union, want);
    let sweeps = rows_for(Owner::ClaudineCli).iter().filter(|row| is_candidate_sweep(row)).count();
    assert_eq!(sweeps, 2);
    assert_eq!(CANDIDATE_PARTS, matrix::GLOB_FILES.len(), "each test must execute one candidate");
    let scheduled: Vec<(usize, usize)> = (0..sweeps)
        .flat_map(|sweep| (0..CANDIDATE_PARTS).map(move |part| (sweep, part)))
        .collect();
    assert_eq!(SCHEDULED_CANDIDATE_ROWS, scheduled, "schedule every candidate of every sweep exactly once");
}

/// `claudine <args>` launched from the cross-repository fixture's launch
/// repository.
fn claudine_from_launch(cli: &CliProcessFixture, fixture: &CrossRepositoryFixture, args: &[&std::ffi::OsStr]) -> Output {
    cli.command_builder()
        // The launch repository decides the `@` scope, which is the subject.
        .ambient_context(&fixture.launch())
        .build()
        .args(args)
        .output()
        .expect("run claudine")
}

/// Completion lines for `claudine __complete … <command> <prompt> <partial>`.
fn complete_from_launch(
    cli: &CliProcessFixture,
    fixture: &CrossRepositoryFixture,
    command: &str,
    prompt: &Path,
    partial: &str,
) -> Vec<String> {
    let args: Vec<&std::ffi::OsStr> = vec![
        "__complete".as_ref(),
        "--current".as_ref(),
        "3".as_ref(),
        "--".as_ref(),
        "claudine".as_ref(),
        command.as_ref(),
        prompt.as_os_str(),
        partial.as_ref(),
    ];
    let output = claudine_from_launch(cli, fixture, &args);
    assert!(output.status.success(), "__complete failed: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Setter completion for a prompt in another repository reads its `$schema`
/// the way composition does: `&`, `^`, and bare root lookups (and the `./`
/// and absolute controls) find the source repository's schema, `@` the
/// launch repository's, in every composition command, for values and for
/// names in authored order.
#[test]
fn external_prompt_schema_completion_keeps_both_anchors() {
    let _ = include_str!("../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs");
    let cli = CliProcessFixture::named("cross_repository_completion");
    let fixture = CrossRepositoryFixture::create(cli.workspace_path());
    let prompts: Vec<_> = fixture
        .schema_references()
        .into_iter()
        .enumerate()
        .map(|(index, (label, reference, owner))| {
            (label, fixture.write_schema_document(&format!("prompt-{index}"), &reference, ""), owner)
        })
        .collect();

    // Each (command, prompt) pair is two spawns; run the pairs on a few
    // threads, keeping failures in pair order.
    let pairs: Vec<_> = ["compose", "inline-compose", "sequence"]
        .into_iter()
        .flat_map(|command| prompts.iter().map(move |(label, prompt, owner)| (command, label, prompt, owner)))
        .collect();
    let chunk = pairs.len().div_ceil(6).max(1);
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = pairs
            .chunks(chunk)
            .map(|pairs| {
                let (cli, fixture) = (&cli, &fixture);
                scope.spawn(move || {
                    let mut failures = Vec::new();
                    for &(command, label, prompt, owner) in pairs {
                        let mut values = complete_from_launch(cli, fixture, command, prompt, "zebra=");
                        values.sort();
                        let mut expected: Vec<String> =
                            owner.zebra_values().iter().map(|value| format!("zebra='{value}'")).collect();
                        expected.sort();
                        if values != expected {
                            failures.push(format!("{command} {label}: values {values:?}, expected {expected:?}"));
                        }
                        let names = complete_from_launch(cli, fixture, command, prompt, "a");
                        if names != ["zebra=", "apple="] {
                            failures.push(format!("{command} {label}: names {names:?}"));
                        }
                    }
                    failures
                })
            })
            .collect();
        handles.into_iter().flat_map(|handle| handle.join().unwrap()).collect()
    });
    assert!(failures.is_empty(), "external prompt completion:\n{}", failures.join("\n"));
}

/// Claudine composition of a prompt in another repository, the behavior
/// completion must match: `@magic.md` reads the launch repository's file, and
/// every `$schema` spelling accepts a value only its expected owner declares.
#[test]
fn external_prompt_composition_keeps_both_anchors() {
    let _ = include_str!("../../../../darkmatter/lib/tests/common/entry_point_parity/mod.rs");
    let cli = CliProcessFixture::named("cross_repository_composition");
    install_claude_stub(&cli);
    let fixture = CrossRepositoryFixture::create(cli.workspace_path());

    let document = fixture.write_magic_document();
    let output = check(&cli, &fixture.launch(), document.as_os_str(), &[], &[]);
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    assert!(
        output.status.success() && stdout.contains(LAUNCH_MAGIC) && !stdout.contains(SOURCE_MAGIC),
        "claudine compose must read the launch `@magic.md`; status {}, stdout:\n{stdout}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );

    let references: Vec<_> = fixture.schema_references().into_iter().enumerate().collect();
    let failures: Vec<String> = spawn_each(references, |(index, (label, reference, owner))| {
        let prompt = fixture.write_schema_document(
            &format!("composed-{index}"),
            &reference,
            &format!("zebra: {}\n", owner.zebra_values()[0]),
        );
        let output = check(&cli, &fixture.launch(), prompt.as_os_str(), &[], &[]);
        (!output.status.success()).then(|| {
            format!("{label} `{reference}` ({owner:?}): {}", strip_ansi(&String::from_utf8_lossy(&output.stderr)))
        })
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "external prompt composition:\n{}", failures.join("\n"));
}

/// A self-contained guarded-inclusion fixture (`doc.md` in the fixture's
/// working directory), checked through [`check`] and composed live by
/// `claudine compose --goose`, with `claudine-fake-goose` installed as
/// `goose` and a stub `claude` for the check.
struct GuardedInclusion {
    cli: CliProcessFixture,
}

/// A dry run's exit status, `(code, severity)` rows, and human stdout.
struct Checked {
    code: Option<i32>,
    rows: Vec<(String, String)>,
    preview: String,
}

/// A live composition's exit status, the prompt the provider received
/// (`None` when it never launched), and its stderr without ANSI.
struct Live {
    success: bool,
    body: Option<String>,
    stderr: String,
}

impl GuardedInclusion {
    fn new(name: &str, document: &str, files: &[(&str, &str)]) -> Self {
        let cli = CliProcessFixture::named(name);
        install_claude_stub(&cli);
        std::fs::copy(
            biscuit_test_harness::bin_exe!("claudine-fake-goose"),
            cli.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
        )
        .expect("the fake provider is built with `test-fixtures`");
        std::fs::write(cli.cwd().join("doc.md"), document).unwrap();
        for (name, content) in files {
            std::fs::write(cli.cwd().join(name), content).unwrap();
        }
        Self { cli }
    }

    fn check(&self) -> Checked {
        let launch = self.cli.cwd();
        let human = check(&self.cli, launch, "doc.md".as_ref(), &[], &[]);
        let json = check(&self.cli, launch, "doc.md".as_ref(), &[], &["--json"]);
        assert_eq!(human.status.code(), json.status.code());
        let report: serde_json::Value = serde_json::from_slice(&json.stdout)
            .unwrap_or_else(|error| panic!("no JSON report ({error}): {}", String::from_utf8_lossy(&json.stdout)));
        let rows = report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (row["code"].as_str().unwrap().to_string(), row["severity"].as_str().unwrap_or_default().to_string()))
            .collect();
        Checked { code: json.status.code(), rows, preview: strip_ansi(&String::from_utf8_lossy(&human.stdout)) }
    }

    fn compose(&self) -> Live {
        let records = self.cli.cwd().join("provider-records");
        let output = self
            .cli
            .command()
            .env("FAKE_DIR", &records)
            .args(["compose", "--goose", "doc.md"])
            .output()
            .expect("claudine runs");
        assert!(!self.cli.audio_spool().exists());
        Live {
            success: output.status.success(),
            body: std::fs::read_to_string(records.join("launch-1.txt")).ok(),
            stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        }
    }
}

const NULL_FOCUS: &str = "---\ntitle: x\nfocus: null\n---\n";
const CONSTANT_FALSE: &str = "condition/always-false";

/// The classification of every warning or error a live run printed, in
/// order: the code each `■` heading names in parentheses, before its time.
fn classified(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| line.starts_with("■ Warning") || line.starts_with("■ Error"))
        .filter_map(|line| {
            let head = &line[..line.rfind(')')?];
            Some(head[head.rfind('(')? + 1..].to_string())
        })
        .collect()
}

fn rows(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(code, severity)| ((*code).to_string(), (*severity).to_string())).collect()
}

/// Row 10: an unguarded quoted null target is skipped with the nullable
/// target warning in the check and in the live run, and the text around it
/// is kept.
#[test]
fn guarded_inclusion_an_unguarded_quoted_null_target_warns_nullable() {
    let doc = GuardedInclusion::new("guarded-inclusion-unguarded-null", &format!("{NULL_FOCUS}Before\n\n::file \"{{{{focus}}}}\"\n\nAfter\n"), &[]);

    let checked = doc.check();
    assert_eq!(checked.code, Some(1), "{:?}", checked.rows);
    assert_eq!(checked.rows, rows(&[("transclude/missing", "warn")]));

    let live = doc.compose();
    assert!(live.success, "{}", live.stderr);
    let body = live.body.expect("the provider launched");
    assert!(body.contains("Before") && body.contains("After"), "{body}");
    assert_eq!(classified(&live.stderr), ["transclude/missing"], "{}", live.stderr);
    assert!(live.stderr.contains("`focus` evaluated to null"), "{}", live.stderr);
}

/// Rows 3 and 4: a quoted null target behind its own `when=` or an
/// enclosing `::block` that does not hold composes without a warning, in
/// the check and live.
#[test]
fn guarded_inclusion_a_guarded_quoted_null_target_is_silent() {
    let body = "Before\n\n::file \"{{focus}}\" when=\"file_exists(focus)\"\n\n::block when=\"file_exists(focus)\"\n::file \"{{focus}}\"\n::end-block\n\nAfter\n";
    let doc = GuardedInclusion::new("guarded-inclusion-guarded-null", &format!("{NULL_FOCUS}{body}"), &[]);

    let checked = doc.check();
    assert_eq!((checked.code, checked.rows), (Some(0), Vec::new()));
    assert!(checked.preview.contains("Before") && checked.preview.contains("After"), "{}", checked.preview);

    let live = doc.compose();
    assert!(live.success, "{}", live.stderr);
    let body = live.body.expect("the provider launched");
    assert!(body.contains("Before") && body.contains("After") && !body.contains("::file"), "{body}");
    assert_eq!(classified(&live.stderr), Vec::<String>::new(), "{}", live.stderr);
}

/// Rows 5, 6, and 7: a missing target behind a false guard composes. Each
/// constant-false guard warns once; a guard that reads the filesystem does
/// not, and an existing child behind a true guard is included.
#[test]
fn guarded_inclusion_missing_targets_behind_false_guards_compose() {
    let body = "Before\n\n::file ./absent.md when=\"false\"\n\n::file ./absent.md when=\"file_exists('./absent.md')\"\n\n::block when=\"false\"\n::file ./absent.md\n::end-block\n\n::file ./child.md when=\"file_exists('./child.md')\"\n\nAfter\n";
    let doc = GuardedInclusion::new(
        "guarded-inclusion-false-guards",
        &format!("---\ntitle: x\n---\n{body}"),
        &[("child.md", "Child content.\n")],
    );

    let checked = doc.check();
    // Warnings alone exit 1.
    assert_eq!(checked.code, Some(1), "{:?}", checked.rows);
    assert_eq!(checked.rows, rows(&[(CONSTANT_FALSE, "warn"), (CONSTANT_FALSE, "warn")]));

    let live = doc.compose();
    assert!(live.success, "{}", live.stderr);
    let body = live.body.expect("the provider launched");
    assert!(body.contains("Before") && body.contains("Child content.") && body.contains("After"), "{body}");
    assert!(!body.contains("absent"), "{body}");
    assert_eq!(classified(&live.stderr), [CONSTANT_FALSE, CONSTANT_FALSE], "{}", live.stderr);
}

/// Row 11, the control: the same missing target with no guard is refused
/// by the check and stops the live run before the provider launches.
#[test]
fn guarded_inclusion_an_active_missing_target_fails() {
    let doc = GuardedInclusion::new("guarded-inclusion-active-missing", "---\ntitle: x\n---\nBefore\n\n::file ./absent.md\n\nAfter\n", &[]);

    let checked = doc.check();
    assert_eq!(checked.code, Some(2), "{:?}", checked.rows);
    assert_eq!(checked.rows, rows(&[("transclude/missing-file", "error")]));

    let live = doc.compose();
    assert!(!live.success, "{}", live.stderr);
    assert_eq!(live.body, None, "{}", live.stderr);
    assert!(live.stderr.contains("absent.md"), "{}", live.stderr);
}

/// A guard that reads a command's output is undecided in the check: the
/// preview keeps the `::block` as written with its `not checked` row and
/// reads nothing inside it. The live run decides it and includes the child.
#[test]
fn guarded_inclusion_a_preview_defers_an_undecided_guard() {
    // `hostname` is a program on every OS; Windows has no `echo` executable.
    let body = "Before\n\n::block when=\"host != ''\"\n::file ./child.md\n::file ./absent.md when=\"false\"\n::end-block\n\nAfter\n";
    let doc = GuardedInclusion::new(
        "guarded-inclusion-preview-deferral",
        &format!("---\ntitle: x\nhost: $(hostname)\n---\n{body}"),
        &[("child.md", "Child content.\n")],
    );
    crate::common::write_shell_permissions(doc.cli.home(), "exact hostname\n");

    let checked = doc.check();
    assert_eq!(checked.code, Some(0), "{:?}", checked.rows);
    assert!(!checked.rows.is_empty() && checked.rows.iter().all(|(code, _)| code == "dm.check.not_checked"), "{:?}", checked.rows);
    assert!(checked.preview.contains("::block when=\"host != ''\""), "{}", checked.preview);
    assert!(!checked.preview.contains("Child content."), "{}", checked.preview);

    let live = doc.compose();
    assert!(live.success, "{}", live.stderr);
    let body = live.body.expect("the provider launched");
    assert!(body.contains("Before") && body.contains("Child content.") && body.contains("After"), "{body}");
    assert!(!body.contains("absent"), "{body}");
    assert_eq!(classified(&live.stderr), [CONSTANT_FALSE], "{}", live.stderr);
}

/// The dry run projects Darkmatter's classification of a `::file` guard:
/// `false` and an escaped constant comparison warn, an explicit `and(…)`
/// call is a call and stays silent. The live run reports the same.
fn assert_constant_shape_preview(name: &str, when: &str, warns: bool) {
    let doc = GuardedInclusion::new(name, &format!("---\ntitle: x\n---\nBefore\n\n::file ./absent.md when={when}\n\nAfter\n"), &[]);
    let expected: &[&str] = if warns { &[CONSTANT_FALSE] } else { &[] };

    let checked = doc.check();
    assert_eq!(checked.code, Some(i32::from(warns)), "{:?}", checked.rows);
    let warned: Vec<_> = expected.iter().map(|code| (*code, "warn")).collect();
    assert_eq!(checked.rows, rows(&warned));

    let live = doc.compose();
    assert!(live.success, "{}", live.stderr);
    let body = live.body.expect("the provider launched");
    assert!(body.contains("Before") && body.contains("After") && !body.contains("absent"), "{body}");
    assert_eq!(classified(&live.stderr), expected, "{}", live.stderr);
}

#[test]
fn constant_false_shape_false_warns_in_the_preview() {
    assert_constant_shape_preview("constant-false-shape-false", r#""false""#, true);
}

#[test]
fn constant_false_shape_escaped_comparison_warns_in_the_preview() {
    assert_constant_shape_preview("constant-false-shape-escaped", r#""\"a\" == \"b\"""#, true);
}

#[test]
fn constant_false_shape_and_call_is_silent_in_the_preview() {
    assert_constant_shape_preview("constant-false-shape-and-call", r#""and(false, true)""#, false);
}

/// A constant-false guard in a `::map` body is reached once per copy and
/// warns once, in the check and live; no copy reads its missing target.
#[test]
fn constant_false_guard_repeated_in_a_map_body_warns_once() {
    let body = "Before\n\n::map names\nItem {{ i }}.\n::file ./absent-{{ i }}.md when=\"false\"\n::end-map\n\nAfter\n";
    let doc = GuardedInclusion::new(
        "constant-false-guard-map",
        &format!("---\ntitle: x\nnames: [x, y, z]\n$schema:\n  names: string[](required)\n---\n{body}"),
        &[],
    );

    let checked = doc.check();
    assert_eq!(checked.code, Some(1), "{:?}", checked.rows);
    assert_eq!(checked.rows, rows(&[(CONSTANT_FALSE, "warn")]));

    let live = doc.compose();
    assert!(live.success, "{}", live.stderr);
    let body = live.body.expect("the provider launched");
    assert!(body.contains("Before") && body.contains("After"), "{body}");
    assert_eq!(body.matches("Item ").count(), 3, "{body}");
    assert!(!body.contains("absent"), "{body}");
    assert_eq!(classified(&live.stderr), [CONSTANT_FALSE], "{}", live.stderr);
}

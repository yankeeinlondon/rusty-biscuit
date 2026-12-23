//! F2/L1: Claudine's `shell/*`, `system/*`, `internal/bug`, and
//! `session/interrupted` wrappers send a typed `reason` (or `invariant`)
//! token and only the facts the `claudine.runtime_wrapper_facts` claim
//! lists, and the shipped templates render them without the fallback or the
//! native message.

use std::path::{Path, PathBuf};

use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::Value;

use crate::composition::error::{FileReferenceContext, MarkdownLoadCause, SequenceLoadCause, SequenceShellCause, ShellApprovalFailure};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
use crate::composition::{CompositionError, SequenceSite};

const FALLBACK: &str = "The message for this event could not be prepared.";
const SECRET: &str = "sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij";

/// The wrapper's occurrence, proven against `claudine.runtime_wrapper_facts`,
/// with its finished message, Markdown escapes removed. `token` is the `invariant` of an
/// `internal/bug` and the `reason` of anything else.
fn proven(error: &CompositionError, code: &str, token: &str) -> (EventOccurrence, String) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error:?} has no occurrence"));
    let detail = occurrence.facts().detail();
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
    let key = if code == "internal/bug" { "invariant" } else { "reason" };
    assert_eq!(detail[key], token, "{error:?}: {detail:#}");
    check_occurrence("claudine.runtime_wrapper_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code: {:#?}", event.facts());
    assert_ne!(event.message(), FALLBACK, "{error:?}: {:#?}", event.facts());
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    assert!(!detail.to_string().contains(&error.to_string()), "the native message is a fact: {detail:#}");
    // The message is Markdown; its escapes are dropped so a test reads prose.
    let message = event.message().replace('\\', "");
    (occurrence, message)
}

fn site(property: &str) -> Box<SequenceSite> {
    Box::new(SequenceSite::at(Path::new("/work/flow.md"), property))
}

fn file(occurrence: &EventOccurrence) -> Option<&str> {
    occurrence.facts().location.as_ref().map(|location| location.file.as_str())
}

fn text<'a>(occurrence: &'a EventOccurrence, key: &str) -> Option<&'a str> {
    occurrence.facts().detail().get(key).and_then(Value::as_str)
}

fn io(kind: std::io::ErrorKind, text: &str) -> std::io::Error {
    std::io::Error::new(kind, text.to_string())
}

#[test]
fn a_refused_command_names_why_it_did_not_run_and_where_it_is_written() {
    let refused = |failure| CompositionError::ShellApprovalUnavailable {
        command: "git push".into(), source_file: PathBuf::from("/work/doc.md"), line: 0, property: Some("start[0].shell".into()), failure,
        authored: None,
    };
    for (error, code, reason, phrase) in [
        (refused(ShellApprovalFailure::NoHandler), "shell/not-approved/non-interactive", "approval_required", "needs approval, and this run could not ask for it"),
        (refused(ShellApprovalFailure::Blacklisted("the blacklist's own sentence".into())), "shell/not-approved/rejected", "blacklisted",
            "is on the built-in list of dangerous commands"),
        (CompositionError::ShellCommandDenied { command: "git push".into(), source_file: PathBuf::from("/work/doc.md"), line: 4, property: None, authored: None },
            "shell/not-approved/rejected", "denied", "was denied when approval was asked for"),
    ] {
        let (occurrence, message) = proven(&error, code, reason);
        assert_eq!(text(&occurrence, "command"), Some("git push"));
        assert_eq!(file(&occurrence), Some("/work/doc.md"));
        assert!(message.contains("The shell command `git push`") && message.contains(phrase), "{message}");
        assert!(!message.contains("the blacklist's own sentence"), "{message}");
        let property = text(&occurrence, "property");
        assert_eq!(message.contains("The command is the value of `start[0].shell`."), property.is_some(), "{message}");
    }
}

#[test]
fn a_command_whose_text_changed_after_approval_shows_both_texts() {
    let error = CompositionError::SequenceShellApprovalChanged {
        command: "deploy {{ seq.target }}".into(), task: "task 2".into(), approved: "deploy staging".into(),
        resolved: format!("deploy {SECRET}"), changed: vec!["seq.target".into()], site: site("tasks[1].shell"),
    };
    let (occurrence, message) = proven(&error, "shell/not-approved/non-interactive", "approval_changed");
    assert_eq!(text(&occurrence, "approved"), Some("deploy staging"));
    assert!(!text(&occurrence, "resolved").unwrap().contains("abcdefghijklmnopqrstuvwxyz"));
    assert_eq!(text(&occurrence, "property"), Some("tasks[1].shell"));
    assert!(message.contains("was approved before the run as `deploy staging`, but it now reads `deploy "), "{message}");
    assert!(message.contains("An approval covers only the exact text that was approved"), "{message}");
    assert_eq!(occurrence.facts().detail()["changed"], serde_json::json!(["seq.target"]));
    assert!(message.contains("These values changed since the approval:") && message.contains("- `seq.target`"), "{message}");
}

#[test]
fn a_sequence_shell_source_names_how_it_failed() {
    let failed = |source| CompositionError::SequenceShellFailed { command: "list-rows".into(), source, site: site("sequence") };
    for (source, code, reason, phrase) in [
        (SequenceShellCause::Unavailable, "shell/not-approved/non-interactive", "approval_required", "needs approval"),
        (SequenceShellCause::Spawn(io(std::io::ErrorKind::NotFound, "no such file (os error 2)")), "shell/failed", "spawn_failed",
            "could not be started. The operating system reported: `no such file (os error 2)`"),
        (SequenceShellCause::Exited { status: "exit status: 2".into(), stderr: format!("fatal: bad token {SECRET}") }, "shell/failed", "execution_failed",
            "ran and exited with a failure status"),
        (SequenceShellCause::Exited { status: "exit status: 2".into(), stderr: String::new() }, "shell/failed", "execution_failed",
            "ran and exited with a failure status"),
    ] {
        let (occurrence, message) = proven(&failed(source), code, reason);
        assert_eq!(text(&occurrence, "command"), Some("list-rows"));
        assert!(message.contains("The shell command `list-rows`") && message.contains(phrase), "{message}");
        if let Some(stderr) = text(&occurrence, "stderr") {
            assert!(stderr.starts_with("fatal: bad token ") && !stderr.contains("abcdefghijklmnopqrstuvwxyz"), "{stderr}");
            assert!(message.contains("The command wrote to stderr: fatal: bad token"), "{message}");
        } else {
            assert!(!message.contains("wrote to stderr"), "{message}");
        }
    }
}

#[test]
fn a_task_command_names_its_stage_exit_code_and_time_limit() {
    let command = || "make check".to_string();
    let task = || "task 3".to_string();
    let os = || io(std::io::ErrorKind::Other, "resource temporarily unavailable");
    for (error, code, reason, phrase) in [
        (CompositionError::SequenceTaskShellExit { task: task(), command: command(), code: 2, site: site("tasks[2].shell") },
            "shell/failed", "execution_failed", "ran and exited with status 2"),
        (CompositionError::SequenceTaskShellSpawn { task: task(), command: command(), source: os(), site: site("tasks[2].shell") },
            "shell/failed", "spawn_failed", "could not be started. The operating system reported: `resource temporarily unavailable`"),
        (CompositionError::SequenceTaskShellWait { task: task(), command: command(), source: os(), site: site("tasks[2].shell") },
            "shell/failed", "wait_failed", "started, but waiting for it to finish failed. The operating system reported: `resource temporarily unavailable`"),
        (CompositionError::SequenceTaskShellIsolation { task: task(), command: command(), source: os(), site: site("tasks[2].shell") },
            "shell/failed", "isolation_failed", "could not be given a process group of its own. The operating system reported: `resource temporarily unavailable`"),
        (CompositionError::SequenceTaskShellTimeout { task: task(), command: command(), seconds: 1.5, site: site("tasks[2].shell") },
            "shell/timed-out", "timeout", "after its time limit of 1500 ms"),
    ] {
        let (occurrence, message) = proven(&error, code, reason);
        assert_eq!((text(&occurrence, "command"), text(&occurrence, "property")), (Some("make check"), Some("tasks[2].shell")));
        assert!(message.contains("The shell command `make check`") && message.contains(phrase), "{message}");
        assert_eq!(occurrence.facts().detail().get("exit_code").and_then(Value::as_i64), (reason == "execution_failed").then_some(2));
        assert_eq!(occurrence.facts().detail().get("timeout_ms").and_then(Value::as_u64), (reason == "timeout").then_some(1500));
    }
}

#[test]
fn a_command_that_could_not_be_prepared_drops_the_wrapper_sentence() {
    let error = CompositionError::SequenceShellResolution {
        command: "run {{ seq.step }}".into(), task: "task 1".into(), approval_closed: false, message: "the authored template was not approved at sequence preflight".into(),
        source: None, site: site("tasks[0].shell"),
    };
    let (occurrence, message) = proven(&error, "shell/failed", "resolution_failed");
    assert_eq!(text(&occurrence, "command"), Some("run {{ seq.step }}"));
    assert!(message.contains("could not be prepared to run") && message.contains("Nothing ran."), "{message}");
    assert!(!message.contains("was not approved at sequence preflight"), "{message}");

    let closed = CompositionError::SequenceShellResolution {
        command: "echo new".into(), task: "task 1".into(), approval_closed: true,
        message: "nested source introduced a command after sequence approval closed".into(), source: None, site: site("tasks[0].shell"),
    };
    let (_, message) = proven(&closed, "shell/failed", "approval_closed");
    assert!(message.contains("The shell command `echo new` first appeared after sequence approval closed"), "{message}");
}

#[test]
fn a_failed_file_operation_names_the_file_and_quotes_the_operating_system() {
    let path = || PathBuf::from("/work/doc.md");
    let denied = || io(std::io::ErrorKind::PermissionDenied, "Permission denied (os error 13)");
    for (error, code, reason, operation, phrase) in [
        (CompositionError::MarkdownLoad { path: path(), source: MarkdownLoadCause::Read(denied()) },
            "system/file/not-readable", "file_load", Some("read"), "`/work/doc.md` could not be read."),
        (CompositionError::InlineArtifactUnreadable { path: path(), source: denied() },
            "system/file/not-readable", "file_load", Some("read"), "`/work/doc.md` could not be read."),
        (CompositionError::SequenceSourceRead { field: None, path: path(), site: site("sequence"), source: denied() },
            "system/file/not-readable", "file_load", Some("read"), "`/work/doc.md` could not be read."),
        (CompositionError::AtomicWriteFailed { path: path(), source: denied() },
            "system/file/not-writable", "atomic_write", Some("write"), "`/work/doc.md` could not be written."),
        (CompositionError::InlineRollbackFailed { path: path(), source: denied() },
            "system/file/not-writable", "inline_rollback", Some("write"), "`/work/doc.md` could not be restored to what it held before the run"),
        (CompositionError::InlineBaselineUnstampable { path: path(), source: Box::new(darkmatter::markdown::MarkdownError::FileLoad(denied())) },
            "system/file/not-writable", "inline_baseline", Some("write"), "`/work/doc.md` could not be written."),
        (CompositionError::InsufficientFilePermissions { path: path(), source: denied() },
            "system/file/not-allowed", "insufficient_permissions", None, "A file operation on `/work/doc.md` was refused"),
    ] {
        let (occurrence, message) = proven(&error, code, reason);
        assert_eq!(text(&occurrence, "operation"), operation, "{error:?}");
        assert_eq!((text(&occurrence, "path"), text(&occurrence, "io_kind")), (Some("/work/doc.md"), Some("permission_denied")));
        assert_eq!(text(&occurrence, "os_error"), Some("Permission denied (os error 13)"));
        assert!(message.contains(phrase), "{message}");
        assert!(message.contains("The operating system reported: `Permission denied (os error 13)`"), "{message}");
        assert_eq!(occurrence.facts().origin, Some(darkmatter::user_events::EventOrigin::Environment));
    }
}

#[test]
fn an_unreadable_reference_keeps_the_reference_and_its_property() {
    let unreadable = || biscuit_file::FileReferenceError::Io { path: "/work/notes.md".into(), source: io(std::io::ErrorKind::PermissionDenied, "denied") };
    let reference = CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: PathBuf::from("/work/doc.md"), event: Some("start".into()), property: "start[0].file".into(),
            reference: "./notes.md".into(), hint: "check the path".into(),
        }),
        source: crate::harness::HarnessError::FileReferenceUnresolvable {
            reference: "./notes.md".into(), source_path: None, resolution: None, source: Box::new(unreadable()),
        },
    };
    let (occurrence, message) = proven(&reference, "system/file/not-readable", "invalid_file_reference");
    assert_eq!((text(&occurrence, "reference"), text(&occurrence, "property")), (Some("./notes.md"), Some("start[0].file")));
    assert!(text(&occurrence, "failure").is_some());
    assert!(message.contains("`start[0].file` names `./notes.md`, which could not be read."), "{message}");

    for (source, reason) in [
        (SequenceLoadCause::Read(io(std::io::ErrorKind::NotFound, "no such file (os error 2)")), "file_load"),
        (SequenceLoadCause::Reference(unreadable()), "invalid_file_reference"),
    ] {
        let error = CompositionError::SequenceReferenceResolution {
            field: crate::composition::sequence::model::ExecutableField::Sequence, reference: "./rows.yaml".into(), resolution: None,
            site: site("sequence"), source,
        };
        let (occurrence, message) = proven(&error, "system/file/not-readable", reason);
        assert_eq!((text(&occurrence, "reference"), text(&occurrence, "property")), (Some("./rows.yaml"), Some("sequence")));
        assert_eq!(text(&occurrence, "os_error").is_some(), reason == "file_load");
        assert!(message.contains("`sequence` names `./rows.yaml`, which could not be read."), "{message}");
    }
}

#[test]
fn an_unreadable_launch_repository_names_the_launch_directory() {
    let error = CompositionError::LaunchRepositoryUnreadable {
        launch_dir: PathBuf::from("/work/project"), source: std::sync::Arc::new(sniff::SniffError::NotARepository("/work/project".into())),
    };
    let (occurrence, message) = proven(&error, "system/file/not-readable", "not_in_repository");
    assert_eq!((text(&occurrence, "path"), text(&occurrence, "operation")), (Some("/work/project"), Some("discover-repository")));
    assert!(message.contains("`/work/project` could not be read") && message.contains("The launch directory is not inside a repository."), "{message}");

    let error = CompositionError::LaunchRepositoryUnreadable {
        launch_dir: PathBuf::from("/work/project"),
        source: std::sync::Arc::new(sniff::SniffError::Io(io(std::io::ErrorKind::PermissionDenied, "Permission denied (os error 13)"))),
    };
    let (occurrence, message) = proven(&error, "system/file/not-readable", "launch_repository_unreadable");
    assert_eq!((text(&occurrence, "path"), text(&occurrence, "io_kind")), (Some("/work/project"), Some("permission_denied")));
    assert!(message.contains("The repository around `/work/project` could not be read"), "{message}");
    assert!(message.contains("`Permission denied (os error 13)`") && message.contains("`.git` folder"), "{message}");
}

#[test]
fn an_interruption_says_what_was_interrupted() {
    let looping = CompositionError::LoopInterrupted { prompt_path: PathBuf::from("/work/plan.md") };
    let (occurrence, message) = proven(&looping, "session/interrupted", "user_interrupt");
    assert_eq!(text(&occurrence, "operation"), Some("loop"));
    assert_eq!(file(&occurrence), Some("/work/plan.md"));
    assert_eq!(occurrence.facts().origin, Some(darkmatter::user_events::EventOrigin::Caller));
    assert!(message.contains("The run was interrupted at the user's request during loop before it finished."), "{message}");

    let picker = CompositionError::AutocompleteCancelled { query: "notes".into() };
    let (occurrence, message) = proven(&picker, "session/interrupted", "autocomplete_cancelled");
    assert_eq!(occurrence.finished().title(), "File Selection Was Cancelled");
    assert!(message.contains("The file picker was closed before a file was chosen, so nothing ran."), "{message}");
    assert!(!message.contains("Review any partial result"), "{message}");
}

#[test]
fn an_internal_wrapper_names_its_check_and_operands() {
    for (error, invariant, operation, operand) in [
        (CompositionError::InlineGuardMissing { source_path: PathBuf::from("/work/doc.md") }, "inline_guard_missing", "inline_compose", None),
        (CompositionError::PreFlightFailed("building the approval set failed".into()), "preflight_failure_untyped", "preflight", None),
        (CompositionError::LifecycleTransitionUnownedAtStage {
            source_path: PathBuf::from("/work/doc.md"), property: "start[0].retry".into(), verb: "retry", stage: "initialize",
            reason: "no coordinator owns the transition".into(),
        }, "lifecycle_transition_unowned", "initialize", Some(("property", "start[0].retry"))),
    ] {
        let (occurrence, message) = proven(&error, "internal/bug", invariant);
        assert_eq!(text(&occurrence, "operation"), Some(operation));
        assert_eq!(occurrence.finished().title(), format!("Internal Error: {invariant}"));
        assert!(message.contains(&format!("its `{invariant}` check failed during `{operation}`")), "{message}");
        assert!(message.contains("This is a defect in the tool, not in your document."), "{message}");
        if let Some((key, value)) = operand {
            assert_eq!(text(&occurrence, key), Some(value));
            assert!(message.contains(value), "{message}");
        }
        assert_eq!(occurrence.facts().origin, Some(darkmatter::user_events::EventOrigin::Internal));
        assert_eq!(occurrence.facts().disposition, Some(darkmatter::user_events::EventDisposition::Unrecoverable));
    }
}

const BYPASS: &str = "claudine.provider_bypass_refusal";
const BYPASS_GUIDANCE: &str = "YOLO applies to the provider's tool permissions. Claudine requires separate approval for this command.";

/// `error` after the launch boundary marks it, with its first record's
/// occurrence proven against the bypass producer and its finished message,
/// Markdown escapes removed.
fn marked(error: CompositionError) -> (CompositionError, EventOccurrence, String) {
    let error = error.with_provider_bypass_requested();
    let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error:?} has no occurrence"));
    check_occurrence(BYPASS, &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
    assert_eq!(occurrence.facts().classification.as_str(), "shell/not-approved/non-interactive");
    assert_eq!(occurrence.facts().detail()["provider_bypass_requested"], Value::Bool(true));
    let message = occurrence.finished().message().replace('\\', "");
    (error, occurrence, message)
}

#[test]
fn a_missing_approval_under_a_bypass_request_tells_every_reader_yolo_approved_nothing() {
    let refusal = || CompositionError::ShellApprovalUnavailable {
        command: "git push".into(), source_file: PathBuf::from("/work/doc.md"), line: 0, property: Some("start[0].shell".into()),
        failure: ShellApprovalFailure::NoHandler, authored: None,
    };
    // The original producer's claim still holds for the unmarked refusal,
    // which says nothing of YOLO.
    let (original, plain) = proven(&refusal(), "shell/not-approved/non-interactive", "approval_required");
    assert!(original.facts().detail().get("provider_bypass_requested").is_none());
    assert!(!plain.contains("YOLO"), "{plain}");

    let (error, occurrence, message) = marked(refusal());
    // Every fact the refusal had is kept beside the new one.
    let mut expected = original.facts().detail().as_object().unwrap().clone();
    expected.insert("provider_bypass_requested".into(), Value::Bool(true));
    assert_eq!(occurrence.facts().detail(), &Value::Object(expected));
    assert_eq!(file(&occurrence), Some("/work/doc.md"));
    for shown in [BYPASS_GUIDANCE, "needs approval, and this run could not ask for it", "Run interactively to approve the command",
        "The command is the value of `start[0].shell`."] {
        assert!(message.contains(shown), "{shown}: {message}");
    }
    // A lifecycle handler reads the same fact as a JSON boolean.
    let lifecycle = LifecycleErrorInfo::from_composition_error(&error).to_value();
    assert_eq!(lifecycle["code"], "shell/not-approved/non-interactive");
    assert_eq!(lifecycle["detail"]["reason"], "approval_required");
    assert_eq!(lifecycle["detail"]["provider_bypass_requested"], Value::Bool(true));
    assert_eq!(error.user_event_occurrence().unwrap().facts().detail()["provider_bypass_requested"], Value::Bool(true));

    // Marking a captured failure again updates its records in place.
    let records = error.captured_records().map(<[_]>::len);
    let again = error.with_provider_bypass_requested();
    assert_eq!(again.captured_records().map(<[_]>::len), records);
    assert!(matches!(again, CompositionError::Captured { .. }), "{again:?}");
}

#[test]
fn a_marked_refusal_keeps_its_exclusion_and_rules() {
    use darkmatter::config::load::ConfigRevision;
    use darkmatter::config::permissions::PolicyExclusion;
    use darkmatter::markdown::compose::shell_expansion::template::SuggestedRules;
    use darkmatter::markdown::compose::{ShellCommandOrigin, ShellExpansionError};
    let required = |exclusion: Option<PolicyExclusion>| CompositionError::ShellExpansionFailed {
        source_path: PathBuf::from("/work/doc.md"),
        error: Box::new(ShellExpansionError::ApprovalRequired {
            ctx: Box::new(biscuit_terminal::errors::SourceContext::new(
                PathBuf::from("/work/doc.md"), PathBuf::from("/work/doc.md"), "---\nrun: $(git status)\n---\nBody.\n",
            )),
            command: "git status".into(),
            save_target: Some(Box::new(PathBuf::from("/home/dev/.darkmatter.yaml"))),
            exclusion: exclusion.map(Box::new),
            origin: ShellCommandOrigin::Frontmatter { key: "run".into(), line: Some(2) },
            suggested_rules: Box::new(SuggestedRules { alternatives: vec![vec!["exact git status".into()]] }),
        }),
    };

    let (_, occurrence, message) = marked(required(None));
    assert_eq!(occurrence.facts().detail()["suggested_rules"], serde_json::json!([{"rules": ["exact git status"]}]));
    assert_eq!(occurrence.facts().detail()["save_target"], "/home/dev/.darkmatter.yaml");
    assert!(message.contains(BYPASS_GUIDANCE) && message.contains("- `exact git status`"), "{message}");

    let exclusion = PolicyExclusion { revision: ConfigRevision::User, file: PathBuf::from("/home/dev/.darkmatter.yaml"), entry: "!prefix git".into() };
    let (_, occurrence, message) = marked(required(Some(exclusion)));
    assert_eq!(occurrence.facts().detail()["exclusion"]["entry"], "!prefix git");
    assert!(message.contains(BYPASS_GUIDANCE), "{message}");
    assert!(message.contains("The entry `!prefix git`"), "the exclusion's remedy survives: {message}");
    assert!(!message.contains("- `exact git status`"), "an excluded command lists no approving rule: {message}");
}

#[test]
fn a_bypass_request_leaves_every_other_refusal_unmarked() {
    let unavailable = |failure| CompositionError::ShellApprovalUnavailable {
        command: "git push".into(), source_file: PathBuf::from("/work/doc.md"), line: 0, property: None, failure, authored: None,
    };
    for error in [
        unavailable(ShellApprovalFailure::Blacklisted("dangerous".into())),
        CompositionError::ShellCommandDenied { command: "git push".into(), source_file: PathBuf::from("/work/doc.md"), line: 4, property: None, authored: None },
        CompositionError::SequenceShellApprovalChanged {
            command: "deploy {{ seq.target }}".into(), task: "task 2".into(), approved: "deploy staging".into(),
            resolved: "deploy prod".into(), changed: vec!["seq.target".into()], site: site("tasks[1].shell"),
        },
        CompositionError::SequenceShellResolution {
            command: "echo new".into(), task: "task 1".into(), approval_closed: true,
            message: "nested source introduced a command after sequence approval closed".into(), source: None, site: site("tasks[0].shell"),
        },
    ] {
        let before = error.user_event_occurrence().map(|occurrence| occurrence.facts().detail().clone());
        let after = error.with_provider_bypass_requested();
        assert!(after.captured_records().is_none(), "an unmarked failure is not captured: {after:?}");
        let detail = after.user_event_occurrence().map(|occurrence| occurrence.facts().detail().clone());
        assert_eq!(detail, before, "{after:?}");
        assert!(detail.unwrap().get("provider_bypass_requested").is_none());
    }
}

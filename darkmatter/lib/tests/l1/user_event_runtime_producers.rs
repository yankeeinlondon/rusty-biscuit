//! F2/L1: the real Darkmatter producers of `shell/*`, `system/*`,
//! `internal/bug`, and `session/interrupted` send a typed token and only the
//! facts their producer index claims, and the shipped templates render them
//! without the fallback message.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use biscuit_terminal::errors::SourceContext;
use darkmatter::editor::{EditorError, RejectReason, SurfaceRequest};
use darkmatter::effects::EffectError;
use darkmatter::lifecycle::cancellation::CancellationCause;
use darkmatter::lifecycle::executor::ShellRunError;
use darkmatter::lifecycle::{LifecycleErrorInfo, md_host};
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
use darkmatter::markdown::compose::shell_expansion::template::{TemplateGrammarError, TemplateTargetError};
use darkmatter::markdown::compose::shell_expansion::types::PolicyIoTarget;
use darkmatter::markdown::compose::{ComposeWarning, ShellCommandOrigin, ShellExpansionError};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use darkmatter::user_events::{UserEvent, execution};
use serde_json::{Value, json};

const FALLBACK: &str = "The message for this event could not be prepared.";

fn context() -> Box<SourceContext> {
    Box::new(SourceContext::new(PathBuf::from("doc.md"), PathBuf::from("doc.md"), "---\nrun: $(tool)\n---\n::shell tool\n"))
}

fn frontmatter() -> ShellCommandOrigin { ShellCommandOrigin::Frontmatter { key: "run".into(), line: Some(2) } }

fn body() -> ShellCommandOrigin { ShellCommandOrigin::Body { line: 4 } }

/// `occurrence`, checked against `producer`'s claim and rendered by its own
/// template; the rendered message never quotes `native`.
fn rendered(producer: &str, occurrence: &EventOccurrence, code: &str, native: &str) -> Arc<UserEvent> {
    assert_eq!(occurrence.facts().classification.as_str(), code, "{native}");
    check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{native}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    assert!(native.is_empty() || !event.message().contains(native), "the native message is quoted: {}", event.message());
    event
}

/// The message as a reader sees it: an interpolated value's Markdown
/// punctuation is backslash-escaped in the stored message.
fn text(event: &UserEvent) -> String { event.message().replace('\\', "") }

/// The first classified record of `error`, with its `reason` token.
fn proven(producer: &str, error: &(dyn std::error::Error + 'static), code: &str, reason: &str) -> (Value, Arc<UserEvent>) {
    let records = error_diagnostics(error);
    let occurrence = records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence: {records:#?}"));
    let detail = occurrence.facts().detail().clone();
    assert_eq!(detail["reason"], reason, "{error}: {detail:#?}");
    let event = rendered(producer, &occurrence, code, &error.to_string());
    (detail, event)
}

/// As [`proven`], for an `internal/bug` whose `invariant` names the check.
fn invariant(producer: &str, error: &(dyn std::error::Error + 'static), invariant: &str) -> (Value, Arc<UserEvent>) {
    let records = error_diagnostics(error);
    let occurrence = records.iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence: {records:#?}"));
    let detail = occurrence.facts().detail().clone();
    assert_eq!(detail["invariant"], invariant, "{error}: {detail:#?}");
    assert!(detail.get("reason").is_none(), "an internal failure sends no prose reason: {detail:#?}");
    let event = rendered(producer, &occurrence, "internal/bug", &error.to_string());
    assert_eq!(event.title(), format!("Internal Error: {invariant}"));
    (detail, event)
}

const SHELL: &str = "darkmatter.execution.shell";
const SYSTEM: &str = "darkmatter.execution.system";
const INTERNAL: &str = "darkmatter.internal";

#[test]
fn a_failed_command_keeps_its_status_and_quotes_stderr_only_when_present() {
    let failed = |stderr: &str, origin: ShellCommandOrigin| ShellExpansionError::ExecutionFailed {
        ctx: context(), command: "git describe".into(), code: 128, stdout: "hidden output".into(), stderr: stderr.into(), origin,
    };
    let (detail, event) = proven(SHELL, &failed("fatal: no names found", body()), "shell/failed", "execution_failed");
    assert_eq!((detail["exit_code"].as_i64(), detail["stderr"].as_str(), detail["command"].as_str()),
        (Some(128), Some("fatal: no names found"), Some("git describe")));
    assert!(detail.get("property").is_none() && detail.get("via").is_none(), "a body command names no key: {detail:#?}");
    assert!(text(&event).contains("`git describe` ran and exited with status 128."), "{}", event.message());
    assert!(text(&event).contains("The command wrote to stderr: fatal: no names found"), "{}", event.message());
    assert!(!text(&event).contains("hidden output"), "{}", event.message());

    let (detail, event) = proven(SHELL, &failed("", frontmatter()), "shell/failed", "execution_failed");
    assert!(detail.get("stderr").is_none(), "an empty stderr is not a fact: {detail:#?}");
    assert_eq!((detail["property"].as_str(), detail["via"].as_str()), (Some("run"), Some("frontmatter")));
    assert!(!text(&event).contains("stderr"), "{}", event.message());
    assert!(text(&event).contains("written in the frontmatter key `run`"), "{}", event.message());
}

#[test]
fn a_command_that_never_ran_names_why() {
    let missing = ShellExpansionError::CommandNotFound { ctx: context(), command: "nosuchtool --x".into(), origin: body() };
    let (detail, event) = proven(SHELL, &missing, "shell/failed", "command_not_found");
    assert!(detail.get("exit_code").is_none(), "{detail:#?}");
    assert_eq!(event.title(), "Shell Command Not Found");

    let spawn = ShellRunError::Spawn { command: "tool".into(), source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied by fixture") };
    let (detail, event) = proven(SHELL, &spawn, "shell/failed", "spawn_failed");
    assert_eq!((detail["command"].as_str(), detail["os_error"].as_str()), (Some("tool"), Some("denied by fixture")));
    assert!(text(&event).contains("The operating system reported: `denied by fixture`"), "{}", event.message());
}

#[test]
fn a_lifecycle_shell_exit_sends_the_status_not_the_host_sentence() {
    let mut info = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "shell", "command `tool` exited with code 0x3");
    execution::shell_exit("tool", 3, &mut info);
    let occurrence = info.event.occurrence().cloned().unwrap();
    assert_eq!(occurrence.facts().detail()["reason"], "execution_failed");
    let event = rendered(SHELL, &occurrence, "shell/failed", "exited with code 0x3");
    assert!(text(&event).contains("`tool` ran and exited with status 3."), "{}", event.message());
}

#[test]
fn a_timeout_carries_its_limit_in_milliseconds() {
    for (limit, shown) in [(Duration::from_millis(125), "time limit of 125 ms"), (Duration::ZERO, "time limit of 0 ms")] {
        let error = ShellExpansionError::Timeout { ctx: context(), command: "npm test".into(), timeout: limit, origin: frontmatter() };
        let (detail, event) = proven(SHELL, &error, "shell/timed-out", "timeout");
        assert_eq!(detail["timeout_ms"].as_u64(), Some(u64::try_from(limit.as_millis()).unwrap()));
        assert_eq!(detail["property"], "run");
        assert!(text(&event).contains(shown), "{}", event.message());
    }
}

#[test]
fn a_malformed_command_names_the_check_that_refused_it() {
    use darkmatter::markdown::compose::shell_expansion::{ShellSyntax, ShellSyntaxRule};
    let parse = |message: &str, syntax: ShellSyntax| ShellExpansionError::ParseDirective { ctx: context(), origin: body(), message: message.into(), syntax };
    let quote = parse("Unterminated single quote", ShellSyntax::of(ShellSyntaxRule::UnterminatedQuote).with("quote", "single"));
    let redirect = parse(
        "Output redirection to arbitrary files is not allowed (>out.txt)",
        ShellSyntax::of(ShellSyntaxRule::ArbitraryRedirect).with("target", "out.txt"),
    );
    let (quote_detail, quote_event) = proven(SHELL, &quote, "shell/malformed", "parse_directive");
    let (redirect_detail, redirect_event) = proven(SHELL, &redirect, "shell/malformed", "parse_directive");
    assert_eq!((&quote_detail["syntax"], &quote_detail["quote"]), (&json!("unterminated_quote"), &json!("single")));
    assert_eq!((&redirect_detail["syntax"], &redirect_detail["target"]), (&json!("arbitrary_redirect"), &json!("out.txt")));
    for (error, detail, event) in [(&quote, &quote_detail, &quote_event), (&redirect, &redirect_detail, &redirect_event)] {
        assert!(detail.get("parser_message").is_none(), "{detail:#}");
        let ShellExpansionError::ParseDirective { message, .. } = error else { unreachable!() };
        assert!(!event.message().contains(message.as_str()), "the native message is not shown: {}", event.message());
    }
    assert!(text(&quote_event).contains("A single quote is opened and never closed. Close it."), "{}", quote_event.message());
    assert!(text(&redirect_event).contains("Redirecting output to `out.txt` is not allowed."), "{}", redirect_event.message());
    assert_ne!(quote_event.message(), redirect_event.message());

    let grammar = ShellExpansionError::TemplateGrammar { ctx: context(), command: "cat {{ file }} | wc".into(), reason: TemplateGrammarError::Pipe, origin: body() };
    let (detail, event) = proven(SHELL, &grammar, "shell/malformed", "template_grammar");
    assert_eq!(detail["grammar"], "pipe");
    assert!(text(&event).contains("pipes (`|`) are not supported there"), "{}", event.message());

    let target = ShellExpansionError::TemplateTarget {
        ctx: context(), command: "cd {{ dir }}".into(), reason: Box::new(TemplateTargetError::NotFound { program: "cd".into() }), origin: frontmatter(),
    };
    let (detail, event) = proven(SHELL, &target, "shell/malformed", "template_target");
    assert_eq!((detail["target_failure"].as_str(), detail["program"].as_str()), (Some("not_found"), Some("cd")));
    assert_eq!(event.title(), "Shell Command Cannot Run Directly");

    let run_target = ShellRunError::Target {
        program: "build.cmd".into(),
        reason: Box::new(TemplateTargetError::Interpreter { path: PathBuf::from("bin/build.cmd"), extension: "cmd".into() }),
    };
    let (detail, event) = proven(SHELL, &run_target, "shell/malformed", "template_target");
    assert_eq!((detail["target_failure"].as_str(), detail["path"].as_str(), detail["extension"].as_str(), detail["command"].as_str()),
        (Some("interpreter"), Some("bin/build.cmd"), Some("cmd"), Some("build.cmd")));
    assert!(text(&event).contains("`bin/build.cmd` needs an interpreter (it is a `.cmd` file)"), "{}", event.message());

    let dynamic = ShellExpansionError::DynamicCommandShape { ctx: context(), command: "{{ tool }} run".into(), key: "tool".into(), origin: body() };
    let (detail, _) = proven(SHELL, &dynamic, "shell/malformed", "dynamic_command_shape");
    assert_eq!(detail["name"], "tool");

    let unevaluated = ShellExpansionError::UnevaluatedDependencyShape {
        ctx: context(), command: "tool".into(), dependency: "frontmatter.token, whose value discovery does not observe".into(), origin: body(),
    };
    let (detail, event) = proven(SHELL, &unevaluated, "shell/malformed", "unevaluated_dependency_shape");
    assert_eq!(detail["dependency"], "frontmatter.token", "only the dependency's name is a fact");
    assert!(text(&event).contains("depends on `frontmatter.token`"), "{}", event.message());
}

#[test]
fn an_unapproved_command_keeps_the_rules_and_the_exclusion_that_decide_it() {
    use darkmatter::config::load::ConfigRevision;
    use darkmatter::config::permissions::PolicyExclusion;
    use darkmatter::markdown::compose::shell_expansion::template::SuggestedRules;
    let required = |exclusion: Option<PolicyExclusion>, rules: Vec<Vec<String>>| ShellExpansionError::ApprovalRequired {
        ctx: context(), command: "git status".into(), save_target: Some(Box::new(PathBuf::from("/home/dev/.darkmatter.yaml"))),
        exclusion: exclusion.map(Box::new), origin: frontmatter(), suggested_rules: Box::new(SuggestedRules { alternatives: rules }),
    };
    let rules = vec![vec!["exact git status".to_string()], vec!["prefix git".to_string()]];
    let (detail, event) = proven(SHELL, &required(None, rules.clone()), "shell/not-approved/non-interactive", "approval_required");
    assert_eq!(detail["suggested_rules"], serde_json::json!([{"rules": ["exact git status"]}, {"rules": ["prefix git"]}]));
    assert_eq!(detail["save_target"], "/home/dev/.darkmatter.yaml");
    assert!(detail.get("exclusion").is_none(), "{detail:#?}");
    for shown in ["- `exact git status`", "- `prefix git`", "in `/home/dev/.darkmatter.yaml`"] {
        assert!(text(&event).contains(shown), "{shown}: {}", event.message());
    }

    let exclusion = PolicyExclusion { revision: ConfigRevision::User, file: PathBuf::from("/home/dev/.darkmatter.yaml"), entry: "!prefix git".into() };
    let (detail, event) = proven(SHELL, &required(Some(exclusion), rules), "shell/not-approved/non-interactive", "approval_required");
    assert_eq!((detail["exclusion"]["entry"].as_str(), detail["exclusion"]["file"].as_str()), (Some("!prefix git"), Some("/home/dev/.darkmatter.yaml")));
    assert!(text(&event).contains("The entry `!prefix git`"), "{}", event.message());
    assert!(!text(&event).contains("- `exact git status`"), "an excluded command lists no approving rule: {}", event.message());

    let (detail, event) = proven(SHELL, &required(None, Vec::new()), "shell/not-approved/non-interactive", "approval_required");
    assert_eq!(detail["suggested_rules"], serde_json::json!([]));
    assert!(text(&event).contains("Run interactively to approve the command"), "{}", event.message());

    let denied = ShellExpansionError::Denied { ctx: context(), command: "git push".into(), origin: body() };
    let (_, event) = proven(SHELL, &denied, "shell/not-approved/rejected", "denied");
    assert_eq!(event.title(), "Shell Command Was Denied");

    let blacklisted = ShellExpansionError::Blacklisted { ctx: context(), command: "rm -rf /".into(), reason: "'rm' is a dangerous command".into(), origin: body() };
    let (detail, event) = proven(SHELL, &blacklisted, "shell/not-approved/rejected", "blacklisted");
    assert_eq!(detail["command"], "rm -rf /");
    assert!(!text(&event).contains("is a dangerous command"), "the native reason is not quoted: {}", event.message());
    assert!(text(&event).contains("built-in list of dangerous commands"), "{}", event.message());

    let skipped = ShellExpansionError::SkippedInDryRun { ctx: context(), command: "git status".into(), origin: body() };
    proven(SHELL, &skipped, "shell/not-approved/non-interactive", "skipped_in_dry_run");
}

/// The missing approval `shell/not-approved/non-interactive` raises, with
/// `exclusion` and `rules` as its policy facts, before and after Claudine's
/// launch boundary marks it as raised under a provider bypass request.
fn bypass_requested(
    exclusion: Option<darkmatter::config::permissions::PolicyExclusion>,
    rules: Vec<Vec<String>>,
) -> (EventOccurrence, EventOccurrence) {
    use darkmatter::markdown::compose::shell_expansion::template::SuggestedRules;
    let error = ShellExpansionError::ApprovalRequired {
        ctx: context(), command: "git status".into(), save_target: Some(Box::new(PathBuf::from("/home/dev/.darkmatter.yaml"))),
        exclusion: exclusion.map(Box::new), origin: frontmatter(), suggested_rules: Box::new(SuggestedRules { alternatives: rules }),
    };
    let records = error_diagnostics(&error);
    let original = records.iter().find_map(|record| record.event.occurrence().cloned()).expect("a classified refusal");
    let mut fact = serde_json::Map::new();
    fact.insert("provider_bypass_requested".into(), Value::Bool(true));
    let marked = original.with_detail_fields(fact);
    (original, marked)
}

#[test]
fn a_missing_approval_under_a_provider_bypass_request_says_yolo_approves_no_command() {
    const BYPASS: &str = "claudine.provider_bypass_refusal";
    const GUIDANCE: &str = "YOLO applies to the provider's tool permissions. Claudine requires separate approval for this command.";
    let rules = vec![vec!["exact git status".to_string()], vec!["prefix git".to_string()]];

    let (original, marked) = bypass_requested(None, rules.clone());
    assert_eq!(marked.facts().detail()["provider_bypass_requested"], Value::Bool(true));
    assert_eq!(marked.facts().detail()["reason"], "approval_required");
    let event = rendered(BYPASS, &marked, "shell/not-approved/non-interactive", "");
    assert_eq!(event.title(), "Shell Command Is Not Approved");
    for shown in [GUIDANCE, "needs approval, and this run could not ask for it", "- `exact git status`", "- `prefix git`"] {
        assert!(text(&event).contains(shown), "{shown}: {}", event.message());
    }
    // The unmarked refusal keeps its own producer's claim and says nothing of YOLO.
    assert!(original.facts().detail().get("provider_bypass_requested").is_none());
    let unmarked = rendered(SHELL, &original, "shell/not-approved/non-interactive", "");
    assert!(!text(&unmarked).contains("YOLO"), "{}", unmarked.message());
    assert!(text(&unmarked).contains("- `exact git status`"), "{}", unmarked.message());

    // A marked refusal under an exclusion keeps the exclusion's remedy.
    use darkmatter::config::load::ConfigRevision;
    let exclusion = darkmatter::config::permissions::PolicyExclusion {
        revision: ConfigRevision::User, file: PathBuf::from("/home/dev/.darkmatter.yaml"), entry: "!prefix git".into(),
    };
    let (_, marked) = bypass_requested(Some(exclusion), rules);
    assert_eq!(marked.facts().detail()["exclusion"]["entry"], "!prefix git");
    let event = rendered(BYPASS, &marked, "shell/not-approved/non-interactive", "");
    assert!(text(&event).contains(GUIDANCE), "{}", event.message());
    assert!(text(&event).contains("The entry `!prefix git`"), "{}", event.message());
    assert!(!text(&event).contains("- `exact git status`"), "an excluded command lists no approving rule: {}", event.message());

    // A false fact is the same as an absent one.
    let (original, _) = bypass_requested(None, Vec::new());
    let mut fact = serde_json::Map::new();
    fact.insert("provider_bypass_requested".into(), Value::Bool(false));
    let event = rendered(BYPASS, &original.with_detail_fields(fact), "shell/not-approved/non-interactive", "");
    assert!(!text(&event).contains("YOLO"), "{}", event.message());
    assert!(text(&event).contains("Run interactively to approve the command"), "{}", event.message());
}

#[test]
fn the_other_shell_refusals_keep_their_guidance_without_the_bypass_fact() {
    // Blacklist, denial, and dry run never say that YOLO was requested, and
    // each keeps its own branch.
    let cases = [
        (ShellExpansionError::Blacklisted { ctx: context(), command: "rm -rf /".into(), reason: "dangerous".into(), origin: body() },
            "shell/not-approved/rejected", "blacklisted", "built-in list of dangerous commands"),
        (ShellExpansionError::Denied { ctx: context(), command: "git push".into(), origin: body() },
            "shell/not-approved/rejected", "denied", "was denied when approval was asked for"),
        (ShellExpansionError::SkippedInDryRun { ctx: context(), command: "git status".into(), origin: body() },
            "shell/not-approved/non-interactive", "skipped_in_dry_run", "a dry run never runs commands"),
    ];
    for (error, code, reason, shown) in cases {
        let (detail, event) = proven(SHELL, &error, code, reason);
        assert!(detail.get("provider_bypass_requested").is_none(), "{reason}: {detail:#?}");
        assert!(text(&event).contains(shown), "{reason}: {}", event.message());
        assert!(!text(&event).contains("YOLO"), "{reason}: {}", event.message());
    }
}

#[test]
fn approval_io_names_the_stream_or_the_policy_file() {
    let broken = || std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied by fixture");
    let input = ShellExpansionError::PolicyIo { target: PolicyIoTarget::ApprovalInput, source: broken() };
    let (detail, event) = proven(SYSTEM, &input, "system/file/not-readable", "policy_io");
    assert_eq!((detail["stream"].as_str(), detail["operation"].as_str(), detail["io_kind"].as_str()), (Some("stdin"), Some("read"), Some("permission_denied")));
    assert!(detail.get("path").is_none(), "{detail:#?}");
    assert_eq!(event.title(), "Approval Answer Could Not Be Read");
    assert!(event.facts().location.is_none());

    let output = ShellExpansionError::PolicyIo { target: PolicyIoTarget::ApprovalOutput, source: broken() };
    let (detail, event) = proven(SYSTEM, &output, "system/file/not-writable", "policy_io");
    assert_eq!((detail["stream"].as_str(), detail["operation"].as_str()), (Some("stderr"), Some("write")));
    assert_eq!(event.title(), "Approval Prompt Could Not Be Written");

    let file = ShellExpansionError::PolicyIo { target: PolicyIoTarget::WriteFile(PathBuf::from("cfg/.darkmatter.yaml")), source: broken() };
    let (detail, event) = proven(SYSTEM, &file, "system/file/not-writable", "policy_io");
    assert_eq!((detail["path"].as_str(), detail["os_error"].as_str()), (Some("cfg/.darkmatter.yaml"), Some("denied by fixture")));
    assert!(detail.get("stream").is_none(), "{detail:#?}");
    assert_eq!(event.title(), "File Could Not Be Written: cfg/.darkmatter.yaml");
    assert!(text(&event).contains("Grant this user write permission"), "{}", event.message());
}

#[test]
fn effect_file_failures_send_the_path_the_kind_and_the_os_message() {
    let io = |kind| std::io::Error::new(kind, "fixture os message");
    let read = EffectError::Read { path: PathBuf::from("notes/in.md"), source: io(std::io::ErrorKind::PermissionDenied) };
    let (detail, event) = proven(SYSTEM, &read, "system/file/not-readable", "effect_read");
    assert_eq!((detail["path"].as_str(), detail["operation"].as_str(), detail["io_kind"].as_str(), detail["os_error"].as_str()),
        (Some("notes/in.md"), Some("read"), Some("permission_denied"), Some("fixture os message")));
    assert!(detail.get("file").is_none() && detail.get("failure").is_none(), "{detail:#?}");
    assert_eq!(event.title(), "File Could Not Be Read: notes/in.md");
    assert!(text(&event).contains("Grant this user read permission"), "{}", event.message());

    let write = EffectError::Write { path: PathBuf::from("notes/out.md"), source: io(std::io::ErrorKind::NotFound) };
    let (detail, event) = proven(SYSTEM, &write, "system/file/not-writable", "effect_write");
    assert_eq!(detail["io_kind"], "not_found");
    assert!(text(&event).contains("Check that its folder exists"), "{}", event.message());

    let outside = EffectError::OutsideMutationRoot { path: PathBuf::from("/etc/hosts"), root: PathBuf::from("/work/project") };
    let (detail, event) = proven(SYSTEM, &outside, "system/file/not-allowed", "outside_mutation_root");
    assert_eq!((detail["path"].as_str(), detail["root"].as_str()), (Some("/etc/hosts"), Some("/work/project")));
    assert!(text(&event).contains("outside the folder this run may change (`/work/project`)"), "{}", event.message());

    let unrepresentable = EffectError::UnrepresentableFileReference {
        destination: PathBuf::from("docs/other.md"), property: "/files/0".into(), reference: "%deep.md".into(),
    };
    let records = error_diagnostics(&unrepresentable);
    let occurrence = records.iter().find_map(|record| record.event.occurrence().cloned()).unwrap();
    let detail = occurrence.facts().detail().clone();
    assert_eq!(detail, json!({"destination": "docs/other.md", "property": "/files/0", "reference": "%deep.md"}));
    let event = rendered(SYSTEM, &occurrence, "system/file/unrepresentable-reference", &unrepresentable.to_string());
    assert_eq!(event.title(), "File Reference Cannot Be Stored: %deep.md");
    assert!(text(&event).contains("The file selected by `%deep.md` cannot be written to `docs/other.md` at `/files/0`"), "{}", event.message());

    let load = MarkdownError::FileLoad(io(std::io::ErrorKind::NotFound));
    let (detail, _) = proven(SYSTEM, &load, "system/file/not-readable", "file_load");
    assert_eq!((detail["io_kind"].as_str(), detail["os_error"].as_str()), (Some("not_found"), Some("fixture os message")));
    assert!(detail.get("path").is_none(), "{detail:#?}");
}

#[test]
fn a_refused_post_sends_the_status_and_where_it_was_redirected() {
    let post = |source| EffectError::Network { url: "https://example.com/hook".into(), source };
    let status = post(biscuit_file::FetchError::HttpError { status: 503, url: "https://example.com/hook".into() });
    let (detail, event) = proven(SYSTEM, &status, "system/network/error-response", "http_status");
    assert_eq!((detail["status_code"].as_u64(), detail["url"].as_str(), detail["operation"].as_str()), (Some(503), Some("https://example.com/hook"), Some("post")));
    assert!(detail.get("failure").is_none(), "{detail:#?}");
    assert!(text(&event).contains("was answered with HTTP status 503"), "{}", event.message());

    let redirect = post(biscuit_file::FetchError::RedirectBlocked { status: 302, location: "https://elsewhere.example/".into() });
    let (detail, event) = proven(SYSTEM, &redirect, "system/network/error-response", "redirect_blocked");
    assert_eq!(detail["redirect_location"], "https://elsewhere.example/");
    assert_eq!(event.title(), "Network Redirect Was Not Followed");

    let header = post(biscuit_file::FetchError::InvalidHeader { header: "etag".into(), value: "\u{1}".into() });
    let (detail, _) = proven(SYSTEM, &header, "system/network/error-response", "invalid_header");
    assert_eq!(detail["header"], "etag");
}

#[test]
fn every_editor_failure_names_its_variant_and_operands() {
    let io = || std::io::Error::new(std::io::ErrorKind::NotFound, "fixture os message");
    let launch = "system/program/launch-failed";
    let (_, event) = proven(SYSTEM, &EditorError::NoEditorFound, launch, "no_editor_found");
    assert_eq!(event.title(), "No Editor Is Available");

    let missing = EditorError::ConfiguredEditorMissing { variable: "EDITOR", value: "nvmi".into() };
    let (detail, event) = proven(SYSTEM, &missing, launch, "configured_editor_missing");
    assert_eq!((detail["variable"].as_str(), detail["command"].as_str()), (Some("EDITOR"), Some("nvmi")));
    assert!(detail.get("property").is_none(), "{detail:#?}");
    assert!(text(&event).contains("`$EDITOR` names `nvmi`, which was not found"), "{}", event.message());

    let cannot_wait = EditorError::ConfiguredEditorCannotWait { variable: "VISUAL", value: "open".into() };
    proven(SYSTEM, &cannot_wait, launch, "configured_editor_cannot_wait");

    let unmatched = EditorError::NoMatchingEditor { requested: SurfaceRequest::Gui, candidates: vec![("vim".into(), RejectReason::NotInstalled)] };
    let (detail, event) = proven(SYSTEM, &unmatched, launch, "no_matching_editor");
    assert_eq!(detail["requested"], "gui");
    assert!(text(&event).contains("No GUI editor was found"), "{}", event.message());

    let exit = EditorError::NonZeroExit { code: 2, editor: "vim".into(), path: PathBuf::from("notes/a.md") };
    let (detail, event) = proven(SYSTEM, &exit, launch, "editor_non_zero_exit");
    assert_eq!((detail["exit_code"].as_i64(), detail["editor"].as_str(), detail["path"].as_str()), (Some(2), Some("vim"), Some("notes/a.md")));
    assert!(text(&event).contains("`vim` exited with status 2 while editing `notes/a.md`"), "{}", event.message());

    let failed = EditorError::LaunchFailed { editor: "vim".into(), full_command: "vim -f notes/a.md".into(), source: io() };
    let (detail, event) = proven(SYSTEM, &failed, launch, "editor_launch_failed");
    assert_eq!((detail["command"].as_str(), detail["io_kind"].as_str(), detail["os_error"].as_str()),
        (Some("vim -f notes/a.md"), Some("not_found"), Some("fixture os message")));
    assert_eq!(event.title(), "Program Could Not Start: vim");

    let step = EditorError::Io { operation: "wait for the editor", source: io() };
    let (detail, _) = proven(SYSTEM, &step, launch, "editor_io");
    assert_eq!((detail["step"].as_str(), detail["operation"].as_str()), (Some("wait_for_the_editor"), Some("edit")));

    let gone = EditorError::Missing { path: PathBuf::from("notes/a.md") };
    let (detail, event) = proven(SYSTEM, &gone, "system/file/not-readable", "edited_file_missing");
    assert_eq!(detail["path"], "notes/a.md");
    assert!(text(&event).contains("deleted while it was open in the editor"), "{}", event.message());

    let cancelled = EditorError::Cancelled { path: PathBuf::from("notes/a.md") };
    let (detail, event) = proven(SYSTEM, &cancelled, "session/interrupted", "editor_cancelled");
    assert_eq!((detail["path"].as_str(), detail["operation"].as_str()), (Some("notes/a.md"), Some("edit")));
    assert_eq!(event.title(), "Edit Was Interrupted");
}

#[test]
fn an_interrupt_sends_a_token_in_place_of_its_sentence() {
    let info = CancellationCause::Interrupt.error_with(&md_host::MdDiagnostics);
    let occurrence = info.event.occurrence().cloned().expect("an interrupt is classified");
    assert_eq!(occurrence.facts().detail(), &serde_json::json!({"reason": "user_interrupt"}));
    let event = rendered("darkmatter.cancellation", &occurrence, "session/interrupted", "user interrupted the run");
    assert!(text(&event).contains("The run was interrupted at the user's request"), "{}", event.message());
}

#[test]
fn configuration_read_and_shell_rule_failures_keep_the_loader_token() {
    use biscuit_file::FileResolutionContext;
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), Some(dir.path().to_path_buf()), Default::default());
    let file = dir.path().join(".darkmatter.yaml");

    for (rules, reason, shown) in [
        ("['sudo make me a sandwich']", "invalid_shell_rule", "is not a rule"),
        ("[123]", "schema_violation", "has the wrong shape"),
    ] {
        std::fs::write(&file, format!("permissions:\n  shell-commands: {rules}\n")).unwrap();
        let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
        let error = snapshot.permissions().unwrap_err();
        let (detail, event) = proven("darkmatter.execution.shell_allowlist", &error, "shell/allowlist/malformed", reason);
        assert!(detail["property"].as_str().unwrap().starts_with("/permissions/shell-commands"), "{detail:#?}");
        assert!(detail.get("file").is_none(), "the location names the file: {detail:#?}");
        assert!(event.facts().location.as_ref().unwrap().file.ends_with(".darkmatter.yaml"));
        assert!(text(&event).contains(shown), "{rules}: {}", event.message());
    }

    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let error = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap_err();
    let (detail, event) = proven(SYSTEM, &error, "system/file/not-readable", "unreadable");
    assert_eq!((detail["operation"].as_str(), detail["revision"].as_str()), (Some("read"), Some("user")));
    assert!(detail["os_error"].as_str().is_some_and(|text| !text.is_empty()), "{detail:#?}");
    assert!(text(&event).contains("The operating system reported: `"), "{}", event.message());
}

#[test]
fn internal_failures_name_the_invariant_and_its_operands() {
    let (detail, event) = invariant(INTERNAL, &MarkdownError::Transform("transform stage violated its invariant".into()), "transform_failed");
    assert_eq!(detail["operation"], "compose");
    assert!(text(&event).contains("its `transform_failed` check failed during `compose`"), "{}", event.message());
    assert!(text(&event).contains("This is a defect in the tool"), "{}", event.message());

    let unapproved = ShellExpansionError::NotPreApproved { ctx: context(), command: "tool run".into(), origin: body(), source_desc: " (fixture)".into() };
    let (detail, event) = invariant(INTERNAL, &unapproved, "shell_not_pre_approved");
    assert_eq!(detail["command"], "tool run");
    assert!(text(&event).contains("the command `tool run`"), "{}", event.message());

    let json = serde_json::from_str::<Value>("{").unwrap_err();
    let (detail, _) = invariant(INTERNAL, &EffectError::SerializeJson(json), "effect_json_serialization");
    assert!(detail.get("name").is_none() && detail.get("command").is_none(), "missing operands stay absent: {detail:#?}");
}

#[test]
fn warnings_without_deferred_facts_take_a_token_from_their_code() {
    let classified = |warning: &ComposeWarning| warning_diagnostic(warning).event.occurrence().cloned().expect("a classified warning");

    let unknown = ComposeWarning::new("future-stage", "a registered producer supplied no classified verdict");
    let occurrence = classified(&unknown);
    assert_eq!(occurrence.facts().detail()["invariant"], "unclassified_warning");
    assert!(occurrence.facts().detail().get("name").is_none());
    rendered(INTERNAL, &occurrence, "internal/bug", "a registered producer supplied no classified verdict");

    let mut coded = ComposeWarning::new("glob", "a warning that only reuses a notice code");
    coded.code = Some(ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE.into());
    let occurrence = classified(&coded);
    assert_eq!(occurrence.facts().detail()["name"], ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE);
    rendered(INTERNAL, &occurrence, "internal/bug", "a warning that only reuses a notice code");

    let mut cache = ComposeWarning::new("remote_cache", "failed to write remote cache entry /tmp/x: disk full");
    cache.code = Some("dm.remote_cache.io_failure".into());
    let occurrence = classified(&cache);
    assert_eq!(occurrence.facts().detail()["reason"], "remote_cache_io");
    let event = rendered(SYSTEM, &occurrence, "system/file/not-writable", "failed to write remote cache entry");
    assert!(text(&event).contains("could not be stored in the remote cache"), "{}", event.message());

    let mut unsaved = ComposeWarning::new("schema-slots", "always allowing `a.md`: the approval was not saved");
    unsaved.code = Some(darkmatter::config::load::CONFIG_NOT_SAVED_CODE.into());
    let occurrence = classified(&unsaved);
    assert_eq!(occurrence.facts().detail()["reason"], "approval_not_saved");
    let event = rendered(SYSTEM, &occurrence, "system/file/not-writable", "always allowing");
    assert_eq!(event.title(), "Approval Was Not Saved");
}

#[test]
fn an_unreachable_or_unreadable_reference_names_what_was_read_not_the_table_phrase() {
    use darkmatter::markdown::compose::ComposeSource;
    use darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostic;
    use darkmatter::markdown::reference::validate::{ReferenceIssue, ReferenceIssueCode, ReferenceSeverity};
    use darkmatter::markdown::reference::{ReferenceKind, ReferenceOrigin, ReferenceSyntax};
    let issue = |code, reference: &str, detail: &str| ReferenceIssue {
        code, message: format!("{reference}: {detail}"), severity: ReferenceSeverity::Error, kind: ReferenceKind::Hyperlink,
        reference_display: reference.to_string(), reference_id: reference.to_string(),
        origin: ReferenceOrigin {
            source: ComposeSource::File(PathBuf::from("/fixture/a.md")), line: 1, span: 0..1,
            syntax: ReferenceSyntax::MarkdownLink, authored: None, section: None,
        },
        included_via: Vec::new(), detail: Some(detail.to_string()), failure: None, supplier: None, resolution: None,
        event: Default::default(), target_error: None,
    };
    let proven = |issue: &ReferenceIssue, code: &str, reason: &str| {
        let record = reference_issue_diagnostic(issue);
        let occurrence = record.event.occurrence().cloned().expect("a classified reference issue");
        assert_eq!(occurrence.facts().detail()["reason"], reason);
        let event = rendered("darkmatter.document_reference.system", &occurrence, code, issue.detail.as_deref().unwrap());
        (occurrence.facts().detail().clone(), event)
    };

    let unreachable = issue(ReferenceIssueCode::RemoteUnreachable, "https://example.invalid/a", "dns lookup failed for the host");
    let (detail, event) = proven(&unreachable, "system/network/unreachable", "remote_unreachable");
    assert_eq!(detail["url"], "https://example.invalid/a");
    assert!(detail.get("reference").is_none(), "{detail:#?}");
    assert!(text(&event).contains("`https://example.invalid/a`"), "{}", event.message());

    let unreadable = issue(ReferenceIssueCode::UnreadableTarget, "./locked.md", "permission denied by the fixture");
    let (detail, event) = proven(&unreadable, "system/file/not-readable", "unreadable_target");
    assert_eq!(detail["reference"], "./locked.md");
    assert_eq!(event.title(), "File Could Not Be Read: ./locked.md");
    assert!(text(&event).contains("names `./locked.md`, which could not be read."), "{}", event.message());
}

#[test]
fn an_unreadable_file_parameter_names_the_reference_and_lists_the_cohort() {
    use darkmatter::findings::{Diagnostic, DiagnosticSource, Severity};
    use darkmatter::user_events::document_schema::{ValidationProblemSite, validation_problems};
    use simplified_schema::yaml_documents::locating_problem;
    use simplified_schema::{FileReferenceDiagnostic, ValidationProblem, ValidationProblemCode};
    const PRODUCER: &str = "darkmatter.validation_detail.system";
    const NATIVE: &str = "permission denied by the fixture";
    let unreadable = |property: &str, raw: &str| ValidationProblem {
        code: ValidationProblemCode::InvalidFileReference, message: format!("`{raw}`: {NATIVE}"),
        file_reference: Some(FileReferenceDiagnostic::ResolutionFailed { raw: raw.into(), failure: biscuit_file::ResolutionFailure::Io }),
        ..locating_problem(&[property.into()])
    };
    let site = || ValidationProblemSite { source: Some(DiagnosticSource::at(Some("doc.md".into()), 2, 1)), ..Default::default() };
    let brief = unreadable("brief", "./locked.md");

    let mut record = Diagnostic::projected("test.schema", Severity::Error, "invalid", None);
    validation_problems(&mut record, [(&brief, site())], true);
    let occurrence = record.event.occurrence().unwrap().clone();
    let detail = occurrence.facts().detail().clone();
    assert_eq!(detail["reason"], "invalid_file_reference", "{detail:#}");
    assert_eq!((detail["property"].as_str(), detail["reference"].as_str(), detail["failure"].as_str()), (Some("/brief"), Some("./locked.md"), Some("io")), "{detail:#}");
    assert!(detail.get("validation_problems").is_none(), "one problem needs no cohort: {detail:#}");
    let event = rendered(PRODUCER, &occurrence, "system/file/not-readable", NATIVE);
    assert_eq!(event.title(), "File Could Not Be Read: ./locked.md");
    assert!(text(&event).contains("`/brief` names `./locked.md`, which could not be read."), "{}", event.message());

    let count = ValidationProblem { code: ValidationProblemCode::TypeMismatch, message: "expected a number".into(), ..locating_problem(&["count".into()]) };
    let mut record = Diagnostic::projected("test.schema", Severity::Error, "invalid", None);
    validation_problems(&mut record, [(&brief, site()), (&count, site())], true);
    let occurrence = record.event.occurrence().unwrap().clone();
    let observed = check_occurrence(PRODUCER, &occurrence).unwrap();
    assert!(observed.iter().any(|path| path == "validation_problems[].reference"), "{observed:?}");
    let items = occurrence.facts().detail()["validation_problems"].as_array().unwrap().clone();
    assert_eq!(items.iter().map(|item| (item["code"].clone(), item["reason"].clone())).collect::<Vec<_>>(), [
        ("system/file/not-readable".into(), "invalid_file_reference".into()),
        ("parameters/invalid-type".into(), "type_mismatch".into()),
    ]);
    let event = rendered(PRODUCER, &occurrence, "system/file/not-readable", NATIVE);
    assert!(text(&event).contains("- `/brief`: names a file that cannot be used"), "{}", event.message());
    assert!(text(&event).contains("- `/count`: has the wrong type"), "{}", event.message());
}

#[test]
fn a_manifest_that_cannot_be_read_sends_the_os_message_in_place_of_the_refusal_sentence() {
    use darkmatter::config::registration::bundle::load_snapshot_with;
    const NATIVE: &str = "permission denied by the fixture";
    let fixture = crate::host_fixtures::Fixture::new();
    let manifest = fixture.manifest();
    let denied = |_: &std::path::Path| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, NATIVE));
    let refusal = load_snapshot_with(&manifest, &fixture.context(), &denied).unwrap_err();
    assert_eq!(refusal.file, manifest);
    let occurrence = refusal.event.occurrence().cloned().expect("a classified manifest refusal");
    let detail = occurrence.facts().detail().clone();
    assert_eq!((detail["reason"].as_str(), detail["os_error"].as_str()), (Some("manifest_unreadable"), Some(NATIVE)), "{detail:#}");
    let event = rendered("darkmatter.registration.system", &occurrence, "system/file/not-readable", "the manifest cannot be read");
    assert!(event.facts().location.as_ref().is_some_and(|location| location.file.ends_with("darkmatter-host.yaml")), "{:#?}", event.facts());
    assert!(text(&event).contains(&format!("The operating system reported: `{NATIVE}`")), "{}", event.message());
}

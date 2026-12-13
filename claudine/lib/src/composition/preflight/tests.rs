use super::*;
use crate::composition::lifecycle_actions::LifecycleActionKind;
use darkmatter::markdown::compose::expression::Expr;
use crate::diagnostics::Diagnostic;
use darkmatter::markdown::compose::shell_expansion::types::{
    ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionError,
};
use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest};
use std::sync::{Arc, Mutex};
use crate::harness::shell::test_support::{saved_rules, user_permissions};

/// `options` prepared against the test process's launch context.
fn request(options: ComposeOptions) -> ComposeRequest {
    ComposeRequest::with_context(options, crate::test_support::context()).unwrap()
}

struct CapturingHandler {
    captured: Arc<Mutex<Vec<ShellApprovalRequest>>>,
}

impl CapturingHandler {
    fn new() -> Self {
        Self {
            captured: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn captured_requests(&self) -> Vec<ShellApprovalRequest> {
        self.captured.lock().unwrap().clone()
    }
}

impl ShellApprovalHandler for CapturingHandler {
    fn approve(
        &self,
        request: ShellApprovalRequest,
    ) -> Result<ShellApprovalDecision, ShellExpansionError> {
        self.captured.lock().unwrap().push(request);
        Ok(ShellApprovalDecision::AllowOnce)
    }
}

struct MockApprovalHandler {
    decision: ShellApprovalDecision,
    call_count: Arc<Mutex<usize>>,
}

impl MockApprovalHandler {
    fn new(decision: ShellApprovalDecision) -> Self {
        Self {
            decision,
            call_count: Arc::new(Mutex::new(0)),
        }
    }

    fn calls(&self) -> usize {
        *self.call_count.lock().unwrap()
    }
}

impl ShellApprovalHandler for MockApprovalHandler {
    fn approve(
        &self,
        _request: ShellApprovalRequest,
    ) -> Result<ShellApprovalDecision, ShellExpansionError> {
        *self.call_count.lock().unwrap() += 1;
        Ok(self.decision.clone())
    }
}

/// Creates a temp home whose permissions allow commands prefixed with the
/// given executables.
fn approval_options_with_whitelist(
    prefixes: &[&str],
) -> (tempfile::TempDir, ShellApprovalOptions) {
    let dir = tempfile::TempDir::new().unwrap();
    let rules: Vec<String> = prefixes.iter().map(|p| format!("prefix {p}")).collect();
    let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
    let options = ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &rules),
        approval_handler: None,
        ..Default::default()
    };
    (dir, options)
}

#[test]
fn empty_sources_returns_empty_approved_set() {
    let options = ShellApprovalOptions::default();
    let result = resolve_shell_approvals(None, None, &options, None, None).unwrap();

    assert!(result.approved_commands.is_empty());
    assert_eq!(result.total_discovered, 0);
    assert_eq!(result.already_whitelisted, 0);
    assert_eq!(result.user_approved, 0);
}

/// Regression: the template `::shell` preflight runs a full compose
/// pipeline. A `success` (lifecycle) frontmatter key that reads a file the
/// run is about to create (`frontmatter(<missing>, …)`) must NOT be
/// resolved at compose time — its `{{ … }}` spans are late-bound and fire
/// only when the event does. The CLI defers the lifecycle keys by passing
/// the registry's `authored_event_keys()` to `with_exclude_keys` in the
/// preflight options;
/// without it, the now-fatal file-reference check aborts preflight before
/// the event that would make the file exist ever runs.
#[test]
fn lifecycle_key_with_missing_file_ref_is_deferred_in_preflight() {
    let doc = "---\n\
status: \"{{ frontmatter('does-not-exist.md', 'ready') }}\"\n\
---\nbody\n";
    let md: Markdown = doc.into();

    // Without the exclusion, the file-ref read on a missing file is fatal.
    let no_exclude = ComposeOptions::new();
    let unguarded = resolve_shell_approvals(
        Some(&md),
        Some(&request(no_exclude.clone())),
        &ShellApprovalOptions::default(),
        None,
        None,
    );
    assert!(
        unguarded.is_err(),
        "a compose-time read of a missing file must be fatal when not deferred"
    );

    // With the lifecycle key excluded (DM1), the key survives raw and
    // preflight succeeds — mirroring the CLI's preflight option builders.
    let excluded = ComposeOptions::new().with_exclude_keys(["status"]);
    let guarded = resolve_shell_approvals(
        Some(&md),
        Some(&request(excluded.clone())),
        &ShellApprovalOptions::default(),
        None,
        None,
    )
    .expect("excluding the lifecycle key must defer its file-ref read past preflight");
    assert!(guarded.approved_commands.is_empty());
}

#[test]
fn no_handler_keeps_generic_message() {
    // The no-handler path keeps the generic provenance-bearing message.
    let md: Markdown = "# Test\n::shell curl https://example.com\n".into();
    let compose_options = ComposeOptions::new();
    let (_dir, options) = approval_options_with_whitelist(&[]);

    let err = resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &options, None, None)
        .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("no approval handler"),
        "expected generic no-handler message; got: {msg}"
    );
}

#[test]
fn discovers_commands_from_template() {
    let md: Markdown = "# Test\n::shell echo hello\n".into();
    let compose_options = ComposeOptions::new();
    let (_dir, approval_options) = approval_options_with_whitelist(&["echo"]);

    let result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &approval_options, None, None)
            .unwrap();

    assert_eq!(result.total_discovered, 1);
    assert!(result.approved_commands.contains_exact("echo hello"));
}

#[test]
fn blacklisted_command_returns_error() {
    let md: Markdown = "# Test\n::shell rm -rf /\n".into();
    let compose_options = ComposeOptions::new();
    let (_dir, approval_options) = approval_options_with_whitelist(&["rm"]);

    let result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &approval_options, None, None);

    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::ShellApprovalUnavailable {
                failure: ShellApprovalFailure::Blacklisted(_),
                ..
            }
        ),
        "expected ShellApprovalUnavailable/Blacklisted, got: {err}"
    );
    // The prose the variant replaced is a user-visible surface; typing the
    // error must not reword it.
    assert!(
        err.to_string().contains("is blacklisted:"),
        "blacklist message must survive the typed variant; got: {err}"
    );
}

/// Every approval failure claims `composition.shell_approval` and projects the
/// authored command, its source, and a matchable `reason` — the distinction a
/// `when:` clause lost when these three all collapsed into
/// `PreFlightFailed(String)`'s `composition.failed` catch-all (Phase 7 finding,
/// ruled in decisions.md §D-14).
#[test]
fn approval_failures_project_a_matchable_reason() {
    let cases = [
        (
            ShellApprovalFailure::Blacklisted("destructive".to_string()),
            "blacklisted",
        ),
        (ShellApprovalFailure::NoHandler, "no_handler"),
    ];

    for (failure, expected_reason) in cases {
        let err = CompositionError::ShellApprovalUnavailable {
            command: "rm -rf /".to_string(),
            source_file: std::path::PathBuf::from("/repo/run.md"),
            line: 12,
            property: None,
            failure,
            authored: None,
        };
        assert_eq!(err.code(), "composition.shell_approval");
        let detail = err.detail();
        assert_eq!(detail["reason"], serde_json::json!(expected_reason));
        assert_eq!(detail["command"], serde_json::json!("rm -rf /"));
        assert_eq!(detail["source_path"], serde_json::json!("/repo/run.md"));
        assert_eq!(detail["line"], serde_json::json!(12));
    }
}

/// A user declining shares the family's code, so one `when:` clause catches
/// every approval failure, and `reason` separates a denial from a blacklist hit.
#[test]
fn a_user_denial_shares_the_approval_code_with_reason_denied() {
    let err = CompositionError::ShellCommandDenied {
        command: "curl example.com".to_string(),
        source_file: std::path::PathBuf::from("/repo/run.md"),
        line: 3,
        property: None,
        authored: None,
    };
    assert_eq!(err.code(), "composition.shell_approval");
    assert_eq!(err.detail()["reason"], serde_json::json!("denied"));
}

/// The lifecycle-stack source carries no line number, and `0` is its sentinel.
/// Projecting `0` would assert a line that does not exist, so it must be `null`
/// — the same absent-optional rule the rest of `err.detail.*` follows.
#[test]
fn a_line_less_source_projects_a_null_line_not_zero() {
    let err = CompositionError::ShellApprovalUnavailable {
        command: "rm -rf /".to_string(),
        source_file: std::path::PathBuf::from("<lifecycle-stack>"),
        line: 0,
        property: None,
        failure: ShellApprovalFailure::NoHandler,
        authored: None,
    };
    assert!(err.detail()["line"].is_null(), "line 0 must project null");
}

/// `PreFlightFailed` keeps the `composition.failed` catch-all deliberately: it
/// is prose covering unrelated failures (the early-binding state builder, a
/// shell-audit error outside the family), so claiming the approval code would
/// mean parsing its `Display` to find a reason — the exact defect this feature
/// exists to remove (decisions.md §D-14).
#[test]
fn preflight_failed_does_not_claim_the_approval_code() {
    let err = CompositionError::PreFlightFailed("building early-binding state failed".to_string());
    assert_eq!(err.code(), "composition.failed");
}

#[test]
fn full_flow_template_with_whitelisted_commands() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test.md");
    std::fs::write(&file_path, "# Test\n::shell echo hello\n").unwrap();


    let md = Markdown::try_from(file_path.as_path()).unwrap();
    let compose_opts = ComposeOptions::new().with_source_file(&file_path);

    let options = ShellApprovalOptions {
        permissions: user_permissions(&temp_dir.path().join("home"), &["prefix echo"]),
        approval_handler: None,
        ..Default::default()
    };

    // Pre-flight should discover and approve "echo hello"
    let result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_opts.clone())), &options, None, None).unwrap();
    assert!(result.approved_commands.contains_exact("echo hello"));

    // Now compose with the pre-approved set — should succeed
    let compose_with_approval = ComposeOptions::new()
        .with_source_file(&file_path)
        .with_pre_approved_commands(result.approved_commands);
    let (composed, _) = md.compose_with(&request(compose_with_approval)).unwrap();
    assert!(composed.content().contains("hello"));
}

/// End-to-end regression for the `review-feature.md` "command not
/// pre-approved" bug. The prompt has:
///
/// - a shell-pending `dir` whose template (`{{ spec || design }}`) is
///   transitively blocked (`design` references `dir`), so it resolves only
///   in the interpolation fallback pass; and
/// - a sibling `iteration` key calling `file_exists()`, a filesystem
///   function that errors during the context-free pre-flight pass.
///
/// Pre-flight must collect the RESOLVED `dirname <spec>` command so the
/// pre-approved set covers exactly what `compose_with` later executes —
/// otherwise execution fails with `NotPreApproved`.
#[test]
fn full_flow_shell_pending_dir_with_context_requiring_sibling_key() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let file_path = temp_dir.path().join("review.md");
    std::fs::write(
        &file_path,
        "---\n\
dir: \"$(dirname '{{ spec || design }}')\"\n\
design: \"{{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}\"\n\
iteration: \"{{ file_exists('design.md') ? 2 : 1 }}\"\n\
---\nReview {{dir}} iteration {{iteration}}\n",
    )
    .unwrap();


    let md = Markdown::try_from(file_path.as_path()).unwrap();
    let overrides = serde_json::json!({ "spec": "fixes/x/spec.md" });
    let compose_opts = ComposeOptions::new()
        .with_source_file(&file_path)
        .with_set_overrides(overrides.clone());

    // Allow `dirname` so pre-flight approves without an interactive handler.
    let options = ShellApprovalOptions {
        permissions: user_permissions(&temp_dir.path().join("home"), &["prefix dirname"]),
        approval_handler: None,
        ..Default::default()
    };

    // Pre-flight must discover the RESOLVED command, not the raw template.
    let result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_opts.clone())), &options, None, None).unwrap();
    assert!(
        result.approved_commands.contains_exact("dirname fixes/x/spec.md"),
        "pre-approved set must contain the resolved command; got: {:?}",
        result.approved_commands
    );

    // Execution against the pre-approved set must succeed — no NotPreApproved.
    let compose_with_approval = ComposeOptions::new()
        .with_source_file(&file_path)
        .with_set_overrides(overrides)
        .with_pre_approved_commands(result.approved_commands);
    let (composed, _) = md.compose_with(&request(compose_with_approval)).unwrap();
    assert!(
        composed.content().contains("fixes/x"),
        "composed body should contain the resolved dir; got: {:?}",
        composed.content()
    );
}

#[test]
fn full_flow_blacklisted_command_aborts_preflight() {
    let content = "# Test\n::shell rm -rf /\n";
    let md: Markdown = content.into();
    let compose_opts = ComposeOptions::new();

    let temp_dir = tempfile::TempDir::new().unwrap();
    let options = ShellApprovalOptions {
        permissions: user_permissions(&temp_dir.path().join("home"), &[]),
        approval_handler: None,
        ..Default::default()
    };

    let err = resolve_shell_approvals(Some(&md), Some(&request(compose_opts.clone())), &options, None, None);
    assert!(err.is_err());
    let msg = err.unwrap_err().to_string();
    assert!(msg.contains("blacklisted"), "got: {msg}");
    // Compose was never called — session would never start
}

#[test]
fn full_flow_unapproved_command_rejected_at_compose_time() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test.md");
    std::fs::write(
        &file_path,
        "# Test\n::shell echo hello\n::shell echo sneaky\n",
    )
    .unwrap();

    // Only pre-approve "echo hello", not "echo sneaky"
    let mut approved = std::collections::HashSet::new();
    approved.insert("echo hello".to_string());

    let options = ComposeOptions::new()
        .with_source_file(&file_path)
        .with_pre_approved_commands(approved);

    let md = Markdown::try_from(file_path.as_path()).unwrap();
    let err = md.compose_with(&request(options)).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("not pre-approved"), "got: {msg}");
}

#[test]
fn allow_once_populates_cache_without_persisting() {
    let md: Markdown = "# Test\n::shell echo test-once\n".into();
    let compose_options = ComposeOptions::new();

    let dir = tempfile::TempDir::new().unwrap();
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::AllowOnce));
    let options = ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };

    let result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &options, None, None).unwrap();

    assert_eq!(result.total_discovered, 1);
    assert_eq!(result.user_approved, 1);
    assert!(result.approved_commands.contains_exact("echo test-once"));
}

#[test]
fn deny_returns_shell_command_denied_error() {
    let md: Markdown = "# Test\n::shell echo test-deny\n".into();
    let compose_options = ComposeOptions::new();

    let dir = tempfile::TempDir::new().unwrap();
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::Deny));
    let options = ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };

    let result = resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &options, None, None);

    assert!(result.is_err());
    assert!(
        matches!(
            result.unwrap_err(),
            CompositionError::ShellCommandDenied { .. }
        ),
        "expected ShellCommandDenied"
    );
}

/// The entry a declined command's event draws: its location link, the
/// marked line, and the lines beside it.
fn declined_entry(dir: &std::path::Path, document: &str) -> String {
    use darkmatter::markdown::compose::RequestSnapshot;
    use darkmatter::user_events::presentation::LogEntry;

    let path = dir.join(document);
    let md = Markdown::try_from(path.as_path()).unwrap();
    let options = ShellApprovalOptions {
        permissions: user_permissions(&dir.join("home"), &[]),
        approval_handler: Some(Arc::new(MockApprovalHandler::new(ShellApprovalDecision::Deny))),
        ..Default::default()
    };
    let request =
        ComposeRequest::prepare(ComposeOptions::new().with_source_file(&path), &RequestSnapshot::new(dir)).unwrap();
    let error = resolve_shell_approvals(Some(&md), Some(&request), &options, None, None).unwrap_err();
    assert!(matches!(error, CompositionError::ShellCommandDenied { authored: Some(_), .. }), "{error:?}");
    let occurrence = error.user_event_occurrence().expect("a classified refusal");
    LogEntry::new(&occurrence, Some(dir)).plain()
}

/// The entry's rows from the location link `link` on, without its border.
fn rows_from<'a>(entry: &'a str, link: &str) -> Vec<&'a str> {
    let rows: Vec<&str> = entry.lines().map(|line| line.trim_start_matches(['┃', '│', '|']).trim()).collect();
    let at = rows.iter().position(|row| *row == link).unwrap_or_else(|| panic!("no `{link}` in:\n{entry}"));
    rows[at..].to_vec()
}

/// A declined command is shown where it was written, as a blacklisted or
/// unapproved one is: a `::shell` line and a shell-block command in the
/// document, and a `::shell` line in a file it transcludes.
#[test]
fn a_declined_command_shows_its_marked_line_and_neighbors() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join("line.md"), "---\ntitle: Top\n---\nBefore.\n::shell frobnicate now\nAfter.\n").unwrap();
    std::fs::write(
        dir.path().join("block.md"),
        "---\ntitle: Top\n---\nBefore.\n::shell-block\nfrobnicate now\n::end-block\nAfter.\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("parent.md"), "---\ntitle: Top\n---\nRoot before.\n::file ./child.md\nRoot after.\n").unwrap();
    std::fs::write(dir.path().join("child.md"), "Child before.\n::shell frobnicate now\nChild after.\n").unwrap();

    let entry = declined_entry(dir.path(), "line.md");
    assert_eq!(rows_from(&entry, "line.md:5:1")[..5], ["line.md:5:1", "Before.", "▶ ::shell frobnicate now", "^", "After."], "{entry}");
    assert!(!entry.contains("title: Top"), "{entry}");

    let entry = declined_entry(dir.path(), "block.md");
    assert_eq!(
        rows_from(&entry, "block.md:6:1")[..7],
        ["block.md:6:1", "Before.", "::shell-block", "▶ frobnicate now", "^", "::end-block", "After."],
        "{entry}"
    );

    let entry = declined_entry(dir.path(), "parent.md");
    assert_eq!(
        rows_from(&entry, "child.md:2:1")[..5],
        ["child.md:2:1", "Child before.", "▶ ::shell frobnicate now", "^", "Child after."],
        "{entry}"
    );
    assert!(!entry.contains("Root before."), "{entry}");
}

#[test]
fn warm_cache_prevents_second_handler_invocation() {
    let md: Markdown = "# Test\n::shell echo cached\n".into();
    let compose_options = ComposeOptions::new();

    let dir = tempfile::TempDir::new().unwrap();
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::AllowOnce));
    let options = ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };

    // First call: handler invoked
    let result1 =
        resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &options, None, None).unwrap();
    assert_eq!(result1.user_approved, 1);
    assert_eq!(handler.calls(), 1);

    // Second call: cache hit, handler NOT invoked
    let result2 =
        resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &options, None, None).unwrap();
    assert_eq!(result2.total_discovered, 1);
    assert_eq!(
        handler.calls(),
        1,
        "handler should not be called again — cache hit"
    );
}

#[test]
fn interactive_handler_is_invoked_for_non_whitelisted_command() {
    let md: Markdown = "# Test\n::shell curl https://example.com\n".into();
    let compose_options = ComposeOptions::new();

    let dir = tempfile::TempDir::new().unwrap();
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::AllowOnce));
    let options = ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };

    let result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &options, None, None).unwrap();

    assert_eq!(
        handler.calls(),
        1,
        "handler must be invoked for non-whitelisted command"
    );
    assert!(
        result
            .approved_commands.contains_exact("curl https://example.com")
    );
    assert_eq!(result.user_approved, 1);
    assert_eq!(result.already_whitelisted, 0);
}

// --- Shared approval cache across sequence steps -----------------------
//
// The sequence orchestrator builds a fresh `ShellApprovalOptions` per
// step (via `build_harness_shell_options_with_cache`) and wires the
// SAME `Arc<Mutex<HashMap>>` approval cache into each one. These
// tests exercise that exact pattern: two independent options structs
// sharing only their approval cache via `Arc::clone`. Each covers a
// different command source so cross-step reuse is proven for every
// path the sequence runner threads through pre-flight.

fn shared_cache_options(
    dir: &tempfile::TempDir,
    handler: Arc<dyn ShellApprovalHandler>,
    cache: Arc<
        Mutex<std::collections::HashMap<darkmatter::markdown::compose::shell_expansion::template::ApprovalKey, crate::harness::shell::CachedApprovalDecision>>,
    >,
) -> ShellApprovalOptions {
    ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: Some(handler),
        approval_cache: cache,
        ..Default::default()
    }
}

#[test]
fn shared_cache_across_distinct_options_prevents_reprompt() {
    // Mirrors the sequence runner: each "step" builds a fresh
    // ShellApprovalOptions but reuses the same approval cache via
    // Arc::clone. A non-whitelisted template `::shell` command
    // approved on step 1 must NOT re-prompt on step 2.
    let md: Markdown = "# Test\n::shell curl https://example.com\n".into();
    let compose_options = ComposeOptions::new();

    let dir = tempfile::TempDir::new().unwrap();
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::AllowOnce));
    let shared_cache = Arc::new(Mutex::new(std::collections::HashMap::new()));

    // Step 1: fresh options, cache wired in.
    let step1 = shared_cache_options(&dir, handler.clone(), Arc::clone(&shared_cache));
    let r1 = resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &step1, None, None).unwrap();
    assert_eq!(r1.user_approved, 1);
    assert_eq!(handler.calls(), 1, "step 1 must prompt once");

    // Step 2: BRAND NEW options, same Arc-cloned cache. Cache hit.
    let step2 = shared_cache_options(&dir, handler.clone(), Arc::clone(&shared_cache));
    let r2 = resolve_shell_approvals(Some(&md), Some(&request(compose_options.clone())), &step2, None, None).unwrap();
    assert_eq!(r2.total_discovered, 1);
    assert_eq!(
        handler.calls(),
        1,
        "step 2 must NOT prompt again — shared cache should be hit"
    );
}

#[test]
fn caller_file_origins_do_not_partition_the_exact_command_approval_cache() {
    use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords};

    let md: Markdown = "# Test\n::shell curl https://example.com\n".into();
    let records = |base: &std::path::Path| -> CallerInputRecords {
        [(
            "spec".to_string(),
            CallerInputRecord::new(
                serde_json::json!("cases/spec.md"),
                biscuit_file::FileResolutionContext::new(base),
            ),
        )]
        .into_iter()
        .collect()
    };
    let first_origin = tempfile::TempDir::new().unwrap();
    let second_origin = tempfile::TempDir::new().unwrap();
    let policy = tempfile::TempDir::new().unwrap();
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::AllowOnce));
    let shared_cache = Arc::new(Mutex::new(std::collections::HashMap::new()));
    let approval_options = shared_cache_options(
        &policy,
        handler.clone(),
        Arc::clone(&shared_cache),
    );

    for origin in [first_origin.path(), second_origin.path()] {
        let compose_options = ComposeOptions::new().with_caller_input_records(records(origin));
        resolve_shell_approvals(
            Some(&md),
            Some(&request(compose_options.clone())),
            &approval_options,
            None,
            None,
        )
        .unwrap();
    }

    assert_eq!(
        handler.calls(),
        1,
        "equal command bytes must reuse approval even when caller file origins differ",
    );
}

#[test]
fn approval_request_carries_real_source_provenance() {
    use darkmatter::markdown::compose::ComposeSource;

    let temp_dir = tempfile::TempDir::new().unwrap();
    let file_path = temp_dir.path().join("template.md");
    std::fs::write(&file_path, "# Test\n::shell curl https://example.com\n").unwrap();

    let md = Markdown::try_from(file_path.as_path()).unwrap();
    let compose_opts = ComposeOptions::new().with_source_file(&file_path);

    let handler = Arc::new(CapturingHandler::new());
    let options = ShellApprovalOptions {
        permissions: user_permissions(&temp_dir.path().join("home"), &[]),
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };

    let _result =
        resolve_shell_approvals(Some(&md), Some(&request(compose_opts.clone())), &options, None, None).unwrap();

    let requests = handler.captured_requests();
    assert_eq!(requests.len(), 1, "handler should be called once");

    let req = &requests[0];
    // The source should be the real file, not a dummy path
    match &req.source {
        ComposeSource::File(path) => {
            assert_eq!(
                path, &file_path,
                "source should be the template file, not a dummy"
            );
        }
        other => panic!("expected File source, got: {other:?}"),
    }
    assert!(
        req.origin.line_number() > 0,
        "line should be the real line number, not 0"
    );
}

use darkmatter::markdown::compose::ComposeContext;

/// Restores the process CWD on drop. CWD-mutating tests are serialized.
struct CwdGuard {
    prior: std::path::PathBuf,
}

impl CwdGuard {
    fn enter(dir: &std::path::Path) -> Self {
        let prior = std::env::current_dir().expect("read CWD");
        std::env::set_current_dir(dir).expect("set CWD");
        Self { prior }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.prior);
    }
}

/// Returns a lifecycle shell fixture whose command interpolates
/// `file_exists(spec)`.
fn lifecycle_with_file_exists_shell()
-> (crate::composition::lifecycle::LifecycleConfig, serde_json::Value) {
    let frontmatter = serde_json::json!({ "spec": "spec.md" });
    let fm_with_event = serde_json::json!({ "spec": "spec.md", "start": [{ "shell": "echo {{ file_exists(spec) }}" }] });
    let config = crate::composition::lifecycle::parse_lifecycle_config(
        &fm_with_event,
        Path::new("<test>"),
    )
    .expect("lifecycle config parses");
    (config, frontmatter)
}

/// Returns the resolved command from the first `start` action.
fn resolved_start_shell_command(
    config: &crate::composition::lifecycle::LifecycleConfig,
) -> String {
    let mut first = None;
    crate::composition::lifecycle::actions::for_each_action(
        config.stack(LifecycleSignal::Start),
        &mut |action| {
            first.get_or_insert(action);
        },
    );
    match &first.expect("start stack present").kind {
        LifecycleActionKind::Shell(shell) => match &shell.command {
            Expr::StringLiteral(s) => s.clone(),
            other => panic!("expected string-literal command, got: {other:?}"),
        },
        other => panic!("expected shell action, got: {other:?}"),
    }
}

#[test]
#[serial_test::serial(preflight_cwd)]
fn lifecycle_shell_read_side_resolves_against_document_dir() {
    let doc_dir = tempfile::TempDir::new().unwrap();
    let launch_dir = tempfile::TempDir::new().unwrap();
    let unrelated = tempfile::TempDir::new().unwrap();
    // spec.md lives under the prompt (document) directory — the base_dir a
    // reference authored inside the document resolves against (D2). The
    // launch-area fallback is diagnostic-only and never a candidate.
    std::fs::write(doc_dir.path().join("spec.md"), "# Spec\n").unwrap();

    let source_path = doc_dir.path().join("prompt.md");
    let (mut config, frontmatter) = lifecycle_with_file_exists_shell();

    // Switch the ambient CWD elsewhere to prove resolution is independent
    // of any post-launch chdir.
    let _cwd = CwdGuard::enter(unrelated.path());

    resolve_lifecycle_shell_commands(
        &mut config,
        &frontmatter,
        &ComposeContext::capture_for_dir(doc_dir.path()),
        &source_path,
        crate::test_support::process_context(),
        Some(launch_dir.path()),
        crate::composition::lifecycle::bindings::EnclosingLoop::Outside,
        None,
    )
    .expect("resolution against the document dir must succeed");

    assert_eq!(
        resolved_start_shell_command(&config),
        "echo true",
        "file_exists(spec) must see spec.md via base_dir (the document directory), CWD-independently",
    );
}

/// A launch-only file is not a candidate for a lifecycle expression authored
/// by the document.
#[test]
#[serial_test::serial(preflight_cwd)]
fn lifecycle_shell_read_side_does_not_resolve_launch_only_file() {
    let doc_dir = tempfile::TempDir::new().unwrap();
    let launch_dir = tempfile::TempDir::new().unwrap();
    let unrelated = tempfile::TempDir::new().unwrap();
    std::fs::write(launch_dir.path().join("spec.md"), "# Spec\n").unwrap();

    let source_path = doc_dir.path().join("prompt.md");
    let (mut config, frontmatter) = lifecycle_with_file_exists_shell();

    let _cwd = CwdGuard::enter(unrelated.path());

    resolve_lifecycle_shell_commands(
        &mut config,
        &frontmatter,
        &ComposeContext::capture_for_dir(doc_dir.path()),
        &source_path,
        crate::test_support::process_context(),
        None,
        crate::composition::lifecycle::bindings::EnclosingLoop::Outside,
        None,
    )
    .expect("resolution still succeeds; file just resolves to absent");

    assert_eq!(
        resolved_start_shell_command(&config),
        "echo false",
        "the launch-only spec.md must be unreachable from the document context",
    );
}

#[test]
#[serial_test::serial(file_resolution_snapshot)]
fn lifecycle_shell_read_side_reuses_all_request_resolution_inputs() {
    let request = tempfile::TempDir::new().unwrap();
    let source_dir = request.path().join("prompts");
    let home = request.path().join("home");
    let magic = request.path().join("magic");
    let package = request.path().join("package");
    for dir in [&source_dir, &home, &magic, &package] {
        std::fs::create_dir_all(dir).unwrap();
    }
    for path in [
        request.path().join("env.flag"),
        home.join("home.flag"),
        magic.join("magic.flag"),
        package.join("package.flag"),
    ] {
        std::fs::write(path, "ready").unwrap();
    }

    let env_ref = "{{CLAUDINE_PREFLIGHT_SNAPSHOT_ROOT}}/env.flag";
    let frontmatter = serde_json::json!({
        "env_ref": env_ref,
        "home_ref": "~/home.flag",
        "magic_ref": "@magic.flag",
        "package_ref": "^package.flag",
    });
    let fm_with_event = serde_json::json!({
        "env_ref": env_ref,
        "home_ref": "~/home.flag",
        "magic_ref": "@magic.flag",
        "package_ref": "^package.flag",
        "start": [
            {
                "shell": concat!(
                    "echo {{ file_exists(env_ref) }} ",
                    "{{ file_exists(home_ref) }} ",
                    "{{ file_exists(magic_ref) }} ",
                    "{{ file_exists(package_ref) }}"
                ),
            },
        ],
    });
    let mut lifecycle = crate::composition::lifecycle::parse_lifecycle_config(
        &fm_with_event,
        Path::new("<test>"),
    )
    .unwrap();
    let snapshot = biscuit_file::FileResolutionContext::from_snapshot(
        request.path(),
        Some(home),
        std::collections::HashMap::from([(
            "CLAUDINE_PREFLIGHT_SNAPSHOT_ROOT".to_string(),
            request.path().display().to_string(),
        )]),
    )
    .with_repository_root(request.path())
    .with_package_area(package)
    .add_magic_path(magic, biscuit_file::PathPosition::Start);

    let ambient = tempfile::TempDir::new().unwrap();
    let _home = test_toolkit::EnvGuard::set_safe("HOME", ambient.path());
    let _env = test_toolkit::EnvGuard::set_safe(
        "CLAUDINE_PREFLIGHT_SNAPSHOT_ROOT",
        ambient.path(),
    );
    resolve_lifecycle_shell_commands(
        &mut lifecycle,
        &frontmatter,
        &ComposeContext::capture_for_dir(request.path()),
        &source_dir.join("prompt.md"),
        &snapshot,
        None,
        crate::composition::lifecycle::bindings::EnclosingLoop::Outside,
        None,
    )
    .unwrap();

    assert_eq!(
        resolved_start_shell_command(&lifecycle),
        "echo true true true true",
    );
}

// ── Signal-scoped audit: the Phase 7 bootstrap safety gate ──────────────────

/// A lifecycle carrying one shell command per event named in `events`, each
/// command distinguishable by its argument.
fn lifecycle_with_shell_per_event(
    events: &[&str],
) -> crate::composition::lifecycle::LifecycleConfig {
    let mut frontmatter = serde_json::Map::new();
    for event in events {
        frontmatter.insert(
            (*event).to_string(),
            serde_json::json!([{ "shell": format!("echo {event}") }]),
        );
    }
    crate::composition::lifecycle::parse_lifecycle_config(
        &serde_json::Value::Object(frontmatter),
        Path::new("<test>"),
    )
    .expect("lifecycle config parses")
}

/// The post-stabilization audit covers all shell-bearing lifecycle events.
#[test]
fn full_audit_covers_every_lifecycle_surface() {
    let config = lifecycle_with_shell_per_event(&["start", "success", "finalize"]);
    let (_dir, options) = approval_options_with_whitelist(&["echo"]);

    let audited = resolve_lifecycle_shell_approvals(
        &config,
        Path::new("<test>"),
        &LifecycleSignal::ALL,
        &options,
    )
    .expect("whitelisted commands approve");

    assert_eq!(
        audited.approved_commands,
        darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals::from(HashSet::from([
            "echo start".to_string(),
            "echo success".to_string(),
            "echo finalize".to_string(),
        ])),
        "got {:?}",
        audited.approved_commands,
    );
}

/// An empty scope discovers nothing — a document with no `initialize` shell
/// passes the gate without touching the approval handler.
#[test]
fn initialize_scoped_audit_of_a_document_without_initialize_shell_is_a_no_op() {
    let config = lifecycle_with_shell_per_event(&["success"]);
    let handler = Arc::new(MockApprovalHandler::new(ShellApprovalDecision::Deny));
    let options = ShellApprovalOptions {
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };

    let gated = resolve_lifecycle_shell_approvals(
        &config,
        Path::new("<test>"),
        &[LifecycleSignal::Initialize],
        &options,
    )
    .expect("nothing to approve");

    assert_eq!(gated.total_discovered, 0);
    assert_eq!(handler.calls(), 0, "no command, no prompt");
}

// --- Template sites and mode-tagged approvals --------------------------
//
// A site whose placeholder reads a late root can be approved only by its
// shape; the session cache keys every decision by execution mode and policy
// root, so an exact decision never answers for a template or the reverse.

use crate::harness::error::HarnessError;
use darkmatter::markdown::compose::shell_expansion::template::{
    ApprovalKey, DeferredShellRoots, TemplateShape,
};

/// The discovered candidates of `content`, with `seq` declared late.
fn late_candidates(content: &str) -> Vec<ShellCandidate> {
    let md: Markdown = content.into();
    md.compose_preflight(&request(
        ComposeOptions::new().with_deferred_shell_roots(DeferredShellRoots::new(["seq"])),
    ))
    .unwrap()
    .candidates
}

struct RecordingDecision {
    decision: ShellApprovalDecision,
    requests: Mutex<Vec<ShellApprovalRequest>>,
}

impl ShellApprovalHandler for RecordingDecision {
    fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        self.requests.lock().unwrap().push(request);
        Ok(self.decision.clone())
    }
}

fn recording(decision: ShellApprovalDecision) -> Arc<RecordingDecision> {
    Arc::new(RecordingDecision {
        decision,
        requests: Mutex::new(Vec::new()),
    })
}

fn template_options(dir: &tempfile::TempDir, handler: Option<Arc<RecordingDecision>>) -> ShellApprovalOptions {
    template_options_with(dir, &[], handler)
}

/// Options whose user permissions (under `dir`) hold `rules`.
fn template_options_with(
    dir: &tempfile::TempDir,
    rules: &[&str],
    handler: Option<Arc<RecordingDecision>>,
) -> ShellApprovalOptions {
    ShellApprovalOptions {
        permissions: user_permissions(dir.path(), rules),
        approval_handler: handler.map(|handler| handler as Arc<dyn ShellApprovalHandler>),
        ..Default::default()
    }
}

#[test]
fn a_template_site_is_offered_its_shape_and_persists_the_template_row() {
    let dir = tempfile::TempDir::new().unwrap();
    let candidates = late_candidates("::shell just test {{ last(seq.outputs) }}\n");
    let handler = recording(ShellApprovalDecision::AllowTemplatePersist);
    let options = template_options(&dir, Some(handler.clone()));

    let shape = crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options).unwrap();
    assert_eq!(shape.canonical_text(), "just test {{ string }}");
    let requests = handler.requests.lock().unwrap();
    let request = &requests[0];
    assert!(!request.offered.exact && request.offered.shape && request.offered.prefix);
    assert_eq!(request.normalized_exact, "");
    assert_eq!(
        request.template.as_ref().unwrap().display,
        "just test {{ last(seq.outputs): string }}"
    );
    assert_eq!(saved_rules(dir.path()), ["template just test {{ string }}"]);
    let cache = options.approval_cache.lock().unwrap();
    assert!(cache.contains_key(&ApprovalKey::template(shape.clone())));
    assert!(!cache.keys().any(|key| matches!(key, ApprovalKey::Exact { .. })));
}

#[test]
fn an_exact_decision_never_answers_for_a_template_site() {
    let dir = tempfile::TempDir::new().unwrap();
    let candidates = late_candidates("::shell just test {{ last(seq.outputs) }}\n");
    // A cached exact approval for every plausible fill, and an exact rule.
    let options = template_options_with(&dir, &["exact just test"], None);
    for bytes in ["just test", "just test x"] {
        options.approval_cache.lock().unwrap().insert(
            ApprovalKey::exact(bytes),
            crate::harness::shell::CachedApprovalDecision::Allowed,
        );
    }
    let error = crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options)
        .expect_err("no template approval exists");
    assert!(matches!(error, HarnessError::ShellApprovalUnavailable { .. }), "{error:?}");

    // And an exact choice the request did not offer authorizes nothing.
    let handler = recording(ShellApprovalDecision::AllowExactPersist);
    let prompted = template_options(&dir, Some(handler));
    let error = crate::harness::shell::validate_and_approve_template_site(&candidates[0], &prompted)
        .expect_err("exact is not offered");
    assert!(matches!(error, HarnessError::ShellCommandDenied { .. }), "{error:?}");
    assert_eq!(saved_rules(dir.path()), ["exact just test"], "nothing was persisted");
}

#[test]
fn a_template_decision_answers_the_rest_of_the_invocation() {
    let first = tempfile::TempDir::new().unwrap();
    let second = tempfile::TempDir::new().unwrap();
    let candidates = late_candidates("::shell just test {{ last(seq.outputs) }}\n");
    let cache = Arc::new(Mutex::new(std::collections::HashMap::new()));
    let handler = recording(ShellApprovalDecision::AllowOnce);
    let options_at = |dir: &tempfile::TempDir| ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: Some(handler.clone() as Arc<dyn ShellApprovalHandler>),
        approval_cache: Arc::clone(&cache),
        ..Default::default()
    };

    crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options_at(&first)).unwrap();
    crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options_at(&first)).unwrap();
    crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options_at(&second)).unwrap();
    // A decision of this run is keyed by the shape alone, never by where a
    // policy file lives.
    assert_eq!(handler.requests.lock().unwrap().len(), 1, "the session cache answers every repeat");
}

#[test]
fn an_exclusion_withholds_a_template_rules_approval_and_names_itself() {
    let dir = tempfile::TempDir::new().unwrap();
    let candidates = late_candidates("::shell just {{ last(seq.outputs) }}\n");
    let handler = recording(ShellApprovalDecision::AllowOnce);
    let options = template_options_with(
        &dir,
        &["template just {{ string }}", "!template just {{ string }}"],
        Some(handler.clone()),
    );

    crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options).unwrap();

    let requests = handler.requests.lock().unwrap();
    assert_eq!(requests.len(), 1, "an excluded shape is asked about");
    assert_eq!(
        requests[0].exclusion.as_ref().map(|exclusion| exclusion.entry.as_str()),
        Some("!template just {{ string }}")
    );
}

#[test]
fn a_builtin_blacklisted_template_is_refused_before_any_rule_or_prompt() {
    let dir = tempfile::TempDir::new().unwrap();
    let candidates = late_candidates("::shell rm {{ last(seq.outputs) }}\n");
    let handler = recording(ShellApprovalDecision::AllowOnce);
    let error = crate::harness::shell::validate_and_approve_template_site(
        &candidates[0],
        &template_options_with(&dir, &["prefix rm", "template rm {{ string }}"], Some(handler.clone())),
    )
    .expect_err("blacklisted");
    assert!(matches!(error, HarnessError::ShellCommandBlacklisted { .. }), "{error:?}");
    assert!(handler.requests.lock().unwrap().is_empty());
}

/// Replaces the user configuration with a directory when asked, so the save
/// that follows the decision fails.
struct BreaksTheConfiguration {
    configuration: std::path::PathBuf,
    decision: ShellApprovalDecision,
}

impl ShellApprovalHandler for BreaksTheConfiguration {
    fn approve(&self, _request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        let _ = std::fs::remove_file(&self.configuration);
        std::fs::create_dir(&self.configuration).unwrap();
        Ok(self.decision.clone())
    }
}

#[test]
fn a_failed_save_keeps_the_runs_approval() {
    for decision in [ShellApprovalDecision::AllowTemplatePersist, ShellApprovalDecision::AllowExactPersist] {
        let dir = tempfile::TempDir::new().unwrap();
        let options = ShellApprovalOptions {
            permissions: user_permissions(dir.path(), &[]),
            approval_handler: Some(Arc::new(BreaksTheConfiguration {
                configuration: dir.path().join(".darkmatter.yaml"),
                decision: decision.clone(),
            })),
            ..Default::default()
        };
        let result = if decision == ShellApprovalDecision::AllowTemplatePersist {
            let candidates = late_candidates("::shell just test {{ last(seq.outputs) }}\n");
            crate::harness::shell::validate_and_approve_template_site(&candidates[0], &options).map(|_| ())
        } else {
            crate::harness::shell::validate_and_approve_command_parts(
                &["just".to_string(), "build".to_string()],
                &options,
                None,
                None,
            )
            .map(|_| ())
        };
        assert!(result.is_ok(), "{decision:?}: {result:?}");
        assert!(
            options
                .approval_cache
                .lock()
                .unwrap()
                .values()
                .all(|cached| *cached == crate::harness::shell::CachedApprovalDecision::Allowed),
            "{decision:?}: the run's approval is cached"
        );
    }
}

#[test]
fn a_template_rule_approves_a_resolved_site_by_shape_and_an_exact_rule_wins() {
    let md: Markdown = "---\nword: hello\n---\n::shell git --version {{ word }}\n".into();
    let shape = TemplateShape::parse_rule("git --version {{ string }}").unwrap();
    let request = request(ComposeOptions::new());
    for (rules, exact, template) in [
        (&["template git --version {{ string }}"][..], false, true),
        (&["exact git --version hello", "template git --version {{ string }}"][..], true, false),
        (&["prefix git"][..], true, false),
    ] {
        let dir = tempfile::TempDir::new().unwrap();
        let options = template_options_with(&dir, rules, None);
        let result = resolve_shell_approvals(Some(&md), Some(&request), &options, None, None).unwrap();
        assert_eq!(result.approved_commands.contains_exact("git --version hello"), exact, "{rules:?}");
        assert_eq!(result.approved_commands.contains_template(&shape), template, "{rules:?}");
    }
}

#[test]
fn an_exclusion_matching_a_sites_bytes_withholds_its_template_rule() {
    let md: Markdown = "---\nword: hello\n---\n::shell git --version {{ word }}\n".into();
    let dir = tempfile::TempDir::new().unwrap();
    let error = resolve_shell_approvals(
        Some(&md),
        Some(&request(ComposeOptions::new())),
        &template_options_with(&dir, &["template git --version {{ string }}", "!exact git --version hello"], None),
        None,
        None,
    )
    .expect_err("the excluded bytes need an approval");
    assert!(
        matches!(error, CompositionError::ShellApprovalUnavailable { failure: ShellApprovalFailure::NoHandler, .. }),
        "{error:?}"
    );
}

#[test]
fn a_late_document_site_without_an_approval_fails_pre_flight_naming_it() {
    let md: Markdown = "::shell just test {{ last(seq.outputs) }}\n".into();
    let dir = tempfile::TempDir::new().unwrap();
    let error = resolve_shell_approvals(
        Some(&md),
        Some(&request(
            ComposeOptions::new().with_deferred_shell_roots(DeferredShellRoots::new(["seq"])),
        )),
        &template_options(&dir, None),
        None,
        None,
    )
    .expect_err("no handler");
    match error {
        CompositionError::ShellApprovalUnavailable { command, failure, .. } => {
            assert_eq!(command, "just test {{ last(seq.outputs) }}");
            assert!(matches!(failure, ShellApprovalFailure::NoHandler));
        }
        other => panic!("expected ShellApprovalUnavailable, got {other:?}"),
    }
}

// ── Every prompt choice and the rule it saves ────────────────────────────
//
// A resolved command with a placeholder is asked about as a site, so its
// prompt offers the exact bytes, the shape, and the program together; a
// command whose value comes later is offered no exact bytes.

const RESOLVED_SITE: &str = "---\nword: hello\n---\n::shell git --version {{ word }}\n";

/// Resolves [`RESOLVED_SITE`] with `dir` as the user's home. `request` does
/// not depend on `dir`, so a test builds it once and shares it across its
/// rows and passes: each build loads the passive configuration again.
fn resolve_site(
    dir: &tempfile::TempDir,
    request: &ComposeRequest,
    handler: Option<Arc<dyn ShellApprovalHandler>>,
) -> (ShellApprovalOptions, Result<PreFlightResult, CompositionError>) {
    let md: Markdown = RESOLVED_SITE.into();
    let options = ShellApprovalOptions {
        permissions: user_permissions(dir.path(), &[]),
        approval_handler: handler,
        ..Default::default()
    };
    let result = resolve_shell_approvals(Some(&md), Some(request), &options, None, None);
    (options, result)
}

#[test]
fn each_choice_at_a_resolved_site_saves_its_row() {
    let shape = TemplateShape::parse_rule("git --version {{ string }}").unwrap();
    // (decision, saved rules, approved by bytes, approved by shape)
    let cases: [(ShellApprovalDecision, &[&str], bool, bool); 5] = [
        (ShellApprovalDecision::AllowExactPersist, &["exact git --version hello"], true, false),
        (ShellApprovalDecision::AllowTemplatePersist, &["template git --version {{ string }}"], false, true),
        (ShellApprovalDecision::AllowCommandPersist, &["prefix git"], true, false),
        (ShellApprovalDecision::AllowOnce, &[], true, false),
        (ShellApprovalDecision::Deny, &[], false, false),
    ];
    let compose_request = request(ComposeOptions::new());
    for (decision, saved, by_bytes, by_shape) in cases {
        let dir = tempfile::TempDir::new().unwrap();
        let handler = recording(decision.clone());

        let (_, result) = resolve_site(&dir, &compose_request, Some(handler.clone()));

        let requests = handler.requests.lock().unwrap();
        assert_eq!(requests.len(), 1, "{decision:?}: one prompt for the site");
        let request = &requests[0];
        assert!(request.offered.exact && request.offered.shape && request.offered.prefix);
        assert_eq!(request.normalized_exact, "git --version hello");
        assert_eq!(request.template.as_ref().unwrap().display, "git --version {{ word: string }}");
        assert_eq!(saved_rules(dir.path()), saved, "{decision:?}");
        match decision {
            ShellApprovalDecision::Deny => {
                assert!(matches!(result, Err(CompositionError::ShellCommandDenied { .. })), "{result:?}");
            }
            _ => {
                let result = result.unwrap();
                assert_eq!(result.approved_commands.contains_exact("git --version hello"), by_bytes, "{decision:?}");
                assert_eq!(result.approved_commands.contains_template(&shape), by_shape, "{decision:?}");
                assert_eq!(result.user_approved, 1, "{decision:?}");
            }
        }
    }
}

#[test]
fn each_choice_at_a_template_site_saves_its_row() {
    let chain = "::shell git --version {{ last(seq.outputs) }} && just build {{ last(seq.outputs) }}\n";
    let rule = "template git --version {{ string }} && just build {{ string }}";
    let candidates = late_candidates(chain);
    let [candidate] = candidates.as_slice() else { panic!("expected one chain site") };
    // (decision, saved rules, approved)
    let cases: [(ShellApprovalDecision, &[&str], bool); 5] = [
        (ShellApprovalDecision::AllowTemplatePersist, &[rule], true),
        (ShellApprovalDecision::AllowCommandPersist, &["prefix git", "prefix just"], true),
        (ShellApprovalDecision::AllowOnce, &[], true),
        (ShellApprovalDecision::Deny, &[], false),
        // Not offered: there are no exact bytes to approve.
        (ShellApprovalDecision::AllowExactPersist, &[], false),
    ];
    for (decision, saved, approved) in cases {
        let dir = tempfile::TempDir::new().unwrap();
        let handler = recording(decision.clone());
        let options = template_options(&dir, Some(handler.clone()));

        let result = crate::harness::shell::validate_and_approve_template_site(candidate, &options);

        let requests = handler.requests.lock().unwrap();
        let [request] = requests.as_slice() else { panic!("expected one prompt for {decision:?}") };
        assert!(!request.offered.exact && request.offered.shape && request.offered.prefix);
        assert_eq!(request.chain_executables, ["git", "just"], "every program of the chain is listed");
        assert_eq!(saved_rules(dir.path()), saved, "{decision:?}");
        assert_eq!(result.is_ok(), approved, "{decision:?}: {result:?}");
        if decision == ShellApprovalDecision::AllowOnce {
            // Once approves the shape for this session only.
            let key = candidate.template_key().unwrap();
            assert_eq!(
                options.approval_cache.lock().unwrap().get(&key),
                Some(&crate::harness::shell::CachedApprovalDecision::Allowed)
            );
        }
    }
}

/// One test per saving choice, so nextest runs them in parallel. Each
/// builds its request once for the first run and both reruns.
macro_rules! saved_choice_tests {
    ($($name:ident => $decision:ident),+ $(,)?) => {
        mod a_saved_choice_answers_the_next_run_without_a_prompt_and_is_not_written_twice {
            use super::*;

            /// Every decision with a test below, for the coverage guard.
            pub(super) const TESTED: &[ShellApprovalDecision] = &[$(ShellApprovalDecision::$decision),+];

            $(
                #[test]
                fn $name() {
                    answers_the_next_run_without_a_prompt(ShellApprovalDecision::$decision);
                }
            )+
        }
    };
}

saved_choice_tests! {
    exact => AllowExactPersist,
    template => AllowTemplatePersist,
    command => AllowCommandPersist,
}

fn answers_the_next_run_without_a_prompt(decision: ShellApprovalDecision) {
    let request = request(ComposeOptions::new());
    let dir = tempfile::TempDir::new().unwrap();
    let (_, first) = resolve_site(&dir, &request, Some(recording(decision.clone())));
    let first = first.unwrap().approved_commands;
    let saved = saved_rules(dir.path());

    for _ in 0..2 {
        let silent = recording(ShellApprovalDecision::Deny);
        let (_, again) = resolve_site(&dir, &request, Some(silent.clone()));
        let again = again.unwrap();
        assert!(silent.requests.lock().unwrap().is_empty(), "{decision:?}: no prompt");
        assert_eq!(again.user_approved, 0, "{decision:?}");
        assert_eq!(again.approved_commands, first, "{decision:?}: the same mode");
        assert_eq!(saved_rules(dir.path()), saved, "{decision:?}");
    }
}

#[test]
fn every_saving_choice_has_a_saved_choice_test() {
    use ShellApprovalDecision::*;
    // The match is exhaustive, so a new decision does not compile until it is
    // classified here and listed in `every`.
    let saves = |decision: &ShellApprovalDecision| match decision {
        AllowExactPersist | AllowTemplatePersist | AllowCommandPersist => true,
        AllowOnce | Deny => false,
    };
    let every = [AllowExactPersist, AllowCommandPersist, AllowTemplatePersist, AllowOnce, Deny];
    let saving: Vec<_> = every.iter().filter(|decision| saves(decision)).collect();
    let tested = a_saved_choice_answers_the_next_run_without_a_prompt_and_is_not_written_twice::TESTED;
    for decision in &saving {
        assert_eq!(tested.iter().filter(|row| row == decision).count(), 1, "{decision:?}: exactly one test");
    }
    assert_eq!(tested.len(), saving.len(), "only saving choices: {tested:?}");
}

#[test]
fn a_failed_save_at_a_resolved_site_still_approves_the_run() {
    let request = request(ComposeOptions::new());
    for decision in [
        ShellApprovalDecision::AllowExactPersist,
        ShellApprovalDecision::AllowTemplatePersist,
        ShellApprovalDecision::AllowCommandPersist,
    ] {
        let dir = tempfile::TempDir::new().unwrap();
        let handler = Arc::new(BreaksTheConfiguration {
            configuration: dir.path().join(".darkmatter.yaml"),
            decision: decision.clone(),
        });

        let (_, result) = resolve_site(&dir, &request, Some(handler));

        assert!(result.is_ok(), "{decision:?}: {result:?}");
    }
}

#[test]
fn invalid_permissions_fail_pre_flight_with_the_configuration_error() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join(".darkmatter.yaml"), "permissions:\n  shell-commands:\n    - frobnicate git\n").unwrap();
    let load = darkmatter::config::load::ConfigSnapshot::load(
        &biscuit_file::FileResolutionContext::from_snapshot(dir.path(), Some(dir.path().to_path_buf()), Default::default()),
        None,
        darkmatter::config::load::ConfigLoadMode::Passive,
    )
    .map(Arc::new);
    let handler = recording(ShellApprovalDecision::AllowOnce);
    let options = ShellApprovalOptions {
        permissions: crate::harness::CapturedPermissions::of_load(load),
        approval_handler: Some(handler.clone() as Arc<dyn ShellApprovalHandler>),
        ..Default::default()
    };
    let md: Markdown = RESOLVED_SITE.into();

    let result = resolve_shell_approvals(Some(&md), Some(&request(ComposeOptions::new())), &options, None, None);

    assert!(
        matches!(
            result,
            Err(CompositionError::PreFlightShellAuditFailed { source: HarnessError::ShellPermissionsInvalid { .. } })
        ),
        "{result:?}"
    );
    assert!(handler.requests.lock().unwrap().is_empty(), "never asked");
}

#[test]
fn a_resolved_site_without_a_handler_is_not_prompted_and_fails_naming_its_bytes() {
    let dir = tempfile::TempDir::new().unwrap();

    let (_, result) = resolve_site(&dir, &request(ComposeOptions::new()), None);

    match result {
        Err(CompositionError::ShellApprovalUnavailable { command, failure, .. }) => {
            assert_eq!(command, "git --version hello");
            assert!(matches!(failure, ShellApprovalFailure::NoHandler));
        }
        other => panic!("expected ShellApprovalUnavailable, got {other:?}"),
    }
    assert!(saved_rules(dir.path()).is_empty());
}

/// A command written in a frontmatter property with no proven line (an
/// inline run's `prompt`) projects that property beside a `null` line, and
/// its message names the property instead of a line.
#[test]
fn a_property_source_projects_its_property_and_a_null_line() {
    let unavailable = CompositionError::ShellApprovalUnavailable {
        command: "echo unpermitted".to_string(),
        source_file: std::path::PathBuf::from("/repo/doc.md"),
        line: 0,
        property: Some("prompt".to_string()),
        failure: ShellApprovalFailure::NoHandler,
        authored: None,
    };
    let denied = CompositionError::ShellCommandDenied {
        command: "echo unpermitted".to_string(),
        source_file: std::path::PathBuf::from("/repo/doc.md"),
        line: 0,
        property: Some("prompt".to_string()),
        authored: None,
    };
    for error in [unavailable, denied] {
        let detail = error.detail();
        assert_eq!(detail["property"], serde_json::json!("prompt"), "{error}");
        assert!(detail["line"].is_null(), "{error}");
        assert!(error.to_string().contains("frontmatter `prompt`"), "{error}");
        assert!(!error.to_string().contains("line 0"), "{error}");
    }
}

/// The approval family's mapping, shared by pre-flight's audit and a
/// `$( … )` sequence source: a decline is `denied`, an unavailable approver
/// is `no_handler`; a blacklist hit is `blacklisted`; any other
/// gate error is outside the family.
#[test]
fn shell_approval_refusal_maps_each_reason_and_nothing_else() {
    use crate::harness::HarnessError;
    let denied = || HarnessError::ShellCommandDenied { command: "echo a".to_string() };
    let with_handler = ShellApprovalOptions {
        approval_handler: Some(Arc::new(CapturingHandler::new())),
        ..Default::default()
    };
    let headless = ShellApprovalOptions::default();
    let blacklisted = HarnessError::ShellCommandBlacklisted { command: "dd".to_string(), reason: "dangerous".to_string() };
    let cases = [
        (denied(), &with_handler, Some("denied")),
        (HarnessError::ShellApprovalUnavailable { command: "echo a".to_string() }, &headless, Some("no_handler")),
        (blacklisted, &headless, Some("blacklisted")),
        (HarnessError::RepoRootRequired { path: "/tmp/x".to_string() }, &headless, None),
    ];
    for (error, options, reason) in cases {
        let refusal = shell_approval_refusal(&error, "echo a", Path::new("seq.md"), 0, Some("sequence".to_string()), options);
        assert_eq!(refusal.as_ref().map(Diagnostic::code), reason.map(|_| "composition.shell_approval"), "{error:?}");
        if let (Some(refusal), Some(reason)) = (refusal, reason) {
            let detail = refusal.detail();
            assert_eq!(
                (&detail["reason"], &detail["command"], &detail["source_path"], &detail["property"], &detail["line"]),
                (&serde_json::json!(reason), &serde_json::json!("echo a"), &serde_json::json!("seq.md"), &serde_json::json!("sequence"), &serde_json::Value::Null),
            );
        }
    }
}

/// A `$( … )` list the built-in blacklist refuses is the error the real
/// expansion raises, judged without running it; an allowed command, and one
/// the gate could not even read as words, are no refusal.
#[test]
fn a_blacklisted_shell_source_is_refused_as_the_run_refuses_it() {
    let refusal = shell_source_blacklist_refusal("dd if=a of=b", Path::new("seq.md")).expect("`dd` is blacklisted");
    assert_eq!(refusal.code(), "composition.shell_approval");
    assert_eq!(refusal.detail()["reason"], serde_json::json!("blacklisted"));
    assert!(refusal.to_string().starts_with("sequence shell source `$(dd if=a of=b)` failed: "), "{refusal}");
    assert!(shell_source_blacklist_refusal("echo a", Path::new("seq.md")).is_none());
    assert!(shell_source_blacklist_refusal("dd if=a | cat", Path::new("seq.md")).is_none());
}

mod lifecycle_call_form;

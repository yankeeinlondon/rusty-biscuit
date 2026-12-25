use super::*;
use crate::composition::ActionLocation;
use crate::composition::lifecycle::LifecycleSignal;
use indexmap::IndexMap;

/// [`super::resolve_proxy_target`] in the context a request naming only
/// `repo_root` gives the source document.
fn resolve_proxy_target(
    target: &str,
    source_path: &std::path::Path,
    repo_root: Option<&std::path::Path>,
) -> Result<std::path::PathBuf, crate::harness::HarnessError> {
    super::resolve_proxy_target(
        target,
        source_path,
        &crate::test_support::document_context(source_path, repo_root),
    )
}

fn retry(max: u32, backoff: RetryBackoff, delay: Duration) -> StackControl {
    StackControl::Retry {
        max_attempts: max,
        backoff,
        delay,
        overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
    }
}

#[test]
fn stop_skip_error_resolve_to_stop() {
    for control in [
        StackControl::Stop,
        StackControl::Skip,
        StackControl::Error { reason: None },
    ] {
        assert_eq!(
            decide_control(&control, 1, 0, 0, true, true),
            ControlDispatch::Stop
        );
    }
}

#[test]
fn retry_post_launch_reinvokes_provider() {
    let control = retry(2, RetryBackoff::Fixed, Duration::ZERO);
    assert_eq!(
        decide_control(&control, 1, 0, 0, false, true),
        ControlDispatch::Retry {
            delay: Duration::ZERO,
            reenter_preflight: false,
        }
    );
}

#[test]
fn retry_pre_launch_re_enters_preflight() {
    let control = retry(1, RetryBackoff::Fixed, Duration::ZERO);
    assert_eq!(
        decide_control(&control, 1, 0, 0, false, false),
        ControlDispatch::Retry {
            delay: Duration::ZERO,
            reenter_preflight: true,
        }
    );
}

#[test]
fn retry_honors_max_attempts_budget() {
    let control = retry(2, RetryBackoff::Fixed, Duration::ZERO);
    // First firing at attempt 1 establishes budget = 1 + 2 = 3.
    let budget = control_budget_for(1, 2);
    assert_eq!(budget, 3);
    // attempt 1 and 2 retry; attempt 3 is exhausted.
    assert!(matches!(
        decide_control(&control, 1, budget, 0, false, true),
        ControlDispatch::Retry { .. }
    ));
    assert!(matches!(
        decide_control(&control, 2, budget, 0, false, true),
        ControlDispatch::Retry { .. }
    ));
    assert_eq!(
        decide_control(&control, 3, budget, 0, false, true),
        ControlDispatch::Exhausted
    );
}

#[test]
fn exponential_backoff_doubles_per_retry() {
    let base = Duration::from_secs(5);
    assert_eq!(
        compute_backoff_delay(base, RetryBackoff::Exponential, 0),
        Duration::from_secs(5)
    );
    assert_eq!(
        compute_backoff_delay(base, RetryBackoff::Exponential, 1),
        Duration::from_secs(10)
    );
    assert_eq!(
        compute_backoff_delay(base, RetryBackoff::Exponential, 2),
        Duration::from_secs(20)
    );
}

#[test]
fn fixed_backoff_is_constant() {
    let base = Duration::from_secs(7);
    for index in 0..4 {
        assert_eq!(
            compute_backoff_delay(base, RetryBackoff::Fixed, index),
            base
        );
    }
}

#[test]
fn exponential_retry_dispatch_applies_doubled_delay() {
    // budget = 3, max_attempts = 2, delay 4s exponential.
    // attempt 1: consumed 0 → 4s; attempt 2: consumed 1 → 8s.
    let control = retry(2, RetryBackoff::Exponential, Duration::from_secs(4));
    assert_eq!(
        decide_control(&control, 1, 3, 0, false, true),
        ControlDispatch::Retry {
            delay: Duration::from_secs(4),
            reenter_preflight: false,
        }
    );
    assert_eq!(
        decide_control(&control, 2, 3, 0, false, true),
        ControlDispatch::Retry {
            delay: Duration::from_secs(8),
            reenter_preflight: false,
        }
    );
}

#[test]
fn resume_with_session_resumes() {
    let control = StackControl::Resume {
        message: "fix it".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    };
    assert_eq!(
        decide_control(&control, 1, 0, 0, true, true),
        ControlDispatch::Resume {
            message: "fix it".to_string(), delay: std::time::Duration::ZERO,
        }
    );
}

#[test]
fn resume_without_session_errors() {
    let control = StackControl::Resume {
        message: "fix it".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    };
    assert_eq!(
        decide_control(&control, 1, 0, 0, false, true),
        ControlDispatch::ResumeWithoutSession
    );
}

#[test]
fn resume_honors_max_attempts() {
    let control = StackControl::Resume {
        message: "again".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    };
    let budget = control_budget_for(1, 1); // 2
    assert!(matches!(
        decide_control(&control, 1, budget, 0, true, true),
        ControlDispatch::Resume { .. }
    ));
    assert_eq!(
        decide_control(&control, 2, budget, 0, true, true),
        ControlDispatch::Exhausted
    );
}

#[test]
fn proxy_dispatches_target() {
    let control = StackControl::Proxy {
        target: "@prompts/other.md".to_string(),
        target_file: None,
        overlay: IndexMap::new(),
        overlay_files: Default::default(),
        location: ActionLocation::new(
            LifecycleSignal::Failure,
            crate::composition::LifecyclePath::root("failure").index(0).field("proxy"),
        ),
    };
    assert_eq!(
        decide_control(&control, 1, 0, 0, false, true),
        ControlDispatch::Proxy {
            target: "@prompts/other.md".to_string(),
        }
    );
}

#[test]
fn recovery_controls_dispatch_event_agnostically() {
    // `decide_control` is event-agnostic: placement (which control is valid
    // in which event) is the parse-time pre-scan's job, so every recovery
    // control dispatches here regardless of the originating event.
    assert!(matches!(
        decide_control(&retry(1, RetryBackoff::Fixed, Duration::ZERO), 1, 0, 0, false, true),
        ControlDispatch::Retry {
            reenter_preflight: false,
            ..
        }
    ));

    let resume = StackControl::Resume {
        message: "continue".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    };
    assert!(matches!(
        decide_control(&resume, 1, 0, 0, true, true),
        ControlDispatch::Resume { .. }
    ));

    let proxy = StackControl::Proxy {
        target: "@x.md".to_string(),
        target_file: None,
        overlay: IndexMap::new(),
        overlay_files: Default::default(),
        location: ActionLocation::new(
            LifecycleSignal::Failure,
            crate::composition::LifecyclePath::root("failure").index(0).field("proxy"),
        ),
    };
    assert!(matches!(
        decide_control(&proxy, 1, 0, 0, false, true),
        ControlDispatch::Proxy { .. }
    ));

    let requeue = StackControl::Defer {
        delay: "5m".to_string(),
        reason: None,
    };
    assert!(matches!(
        decide_control(&requeue, 1, 0, 0, false, true),
        ControlDispatch::Defer { .. }
    ));
}

#[test]
fn requeue_carries_delay_and_reason() {
    let control = StackControl::Defer {
        delay: "5m".to_string(),
        reason: Some("later".to_string()),
    };
    assert_eq!(
        decide_control(&control, 1, 0, 0, false, true),
        ControlDispatch::Defer {
            delay: "5m".to_string(),
            reason: Some("later".to_string()),
        }
    );
}

#[test]
fn resolve_proxy_target_resolves_existing_relative_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("prompt.md");
    std::fs::write(&source, "---\n---\n").unwrap();
    let target = dir.path().join("other.md");
    std::fs::write(&target, "---\n---\n").unwrap();

    let resolved = resolve_proxy_target("other.md", &source, None).unwrap();
    assert_eq!(resolved, target);
}

#[test]
fn resolve_proxy_target_resolves_repo_relative() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("sub/prompt.md");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "---\n---\n").unwrap();
    let target = dir.path().join("prompts/next.md");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "---\n---\n").unwrap();

    let resolved =
        resolve_proxy_target("@prompts/next.md", &source, Some(dir.path())).unwrap();
    assert_eq!(resolved, target);
}

#[test]
fn proxy_handoff_allowed_rejects_self_and_cycles() {
    let a = std::path::PathBuf::from("/p/a.md");
    let b = std::path::PathBuf::from("/p/b.md");

    // Empty chain: anything is allowed.
    assert!(proxy_handoff_allowed(&[], &a));
    // First hop recorded; re-proxying to the same doc is a self-cycle.
    assert!(!proxy_handoff_allowed(std::slice::from_ref(&a), &a));
    // A -> B is fine; A -> B -> A closes a cycle.
    assert!(proxy_handoff_allowed(std::slice::from_ref(&a), &b));
    assert!(!proxy_handoff_allowed(&[a.clone(), b.clone()], &a));
}

#[test]
fn request_scoped_proxy_resolution_rejects_lexical_a_b_a_cycle() {
    let dir = tempfile::tempdir().unwrap();
    let prompts = dir.path().join("prompts");
    std::fs::create_dir_all(&prompts).unwrap();
    let a = prompts.join("a.md");
    let b = prompts.join("b.md");
    std::fs::write(&a, "---\n---\n").unwrap();
    std::fs::write(&b, "---\n---\n").unwrap();

    let context = biscuit_file::FileResolutionContext::new(&prompts)
        .with_source_path(&a)
        .with_repository_root(dir.path());
    let resolved_b = super::resolve_proxy_target("./b.md", &a, &context).unwrap();
    let resolved_a = super::resolve_proxy_target("././a.md", &b, &context).unwrap();
    let authored_a_identity = prompts.join("nested/../a.md");
    let chain = vec![authored_a_identity, resolved_b];

    assert!(!proxy_handoff_allowed(&chain, &resolved_a));
}

#[test]
fn proxy_handoff_allowed_enforces_hop_limit() {
    // A chain at the hop limit rejects any further hand-off, even to a
    // never-seen document.
    let chain: Vec<std::path::PathBuf> = (0..MAX_PROXY_HOPS)
        .map(|i| std::path::PathBuf::from(format!("/p/{i}.md")))
        .collect();
    let fresh = std::path::PathBuf::from("/p/fresh.md");
    assert!(!proxy_handoff_allowed(&chain, &fresh));
    // One below the limit still allows a fresh target.
    assert!(proxy_handoff_allowed(&chain[..MAX_PROXY_HOPS - 1], &fresh));
}

#[test]
fn resolve_proxy_target_missing_file_errors() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("prompt.md");
    std::fs::write(&source, "---\n---\n").unwrap();

    let err = resolve_proxy_target("nope.md", &source, None).unwrap_err();
    assert!(
        matches!(err, crate::harness::HarnessError::PathResolutionFailed { .. }),
        "unexpected variant: {err:?}"
    );
    assert!(
        err.to_string().contains("does not exist"),
        "unexpected: {err}"
    );
}

/// Finalized-reference D3 supersedes ctx-launch-anchor review-3 Finding 4:
/// a bare document-authored proxy target is source-first. With the same basename
/// present at both the repository root and the authoring document's directory,
/// the proxy resolves to the authoring document's copy.
#[test]
fn resolve_proxy_target_prefers_source_directory_for_implicit() {
    let repo = tempfile::tempdir().unwrap();
    let source = repo.path().join("prompts/run.md");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "---\n---\n").unwrap();
    let repo_copy = repo.path().join("plan.md");
    std::fs::write(&repo_copy, "---\n---\n").unwrap();
    let source_copy = repo.path().join("prompts/plan.md");
    std::fs::write(&source_copy, "---\n---\n").unwrap();

    let resolved = resolve_proxy_target("plan.md", &source, Some(repo.path())).unwrap();
    assert_eq!(
        resolved, source_copy,
        "implicit proxy target must resolve from the source directory first"
    );
}

#[test]
fn resolve_proxy_target_repository_scoped_reference_prefers_package_area() {
    let repo = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(repo.path()).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"claudine/lib\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    let package_area = root.join("claudine");
    let member = package_area.join("lib");
    std::fs::create_dir_all(member.join("src")).unwrap();
    std::fs::create_dir_all(member.join("prompts")).unwrap();
    std::fs::write(
        member.join("Cargo.toml"),
        "[package]\nname = \"fixture-claudine\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(member.join("src/lib.rs"), "").unwrap();
    let source = member.join("prompts/run.md");
    std::fs::write(&source, "---\n---\n").unwrap();
    std::fs::write(root.join("shared.md"), "repository decoy").unwrap();
    let package_target = package_area.join("shared.md");
    std::fs::write(&package_target, "package").unwrap();

    assert_eq!(
        resolve_proxy_target("^shared.md", &source, Some(&root)).unwrap(),
        package_target,
    );
}

/// An explicit `./` proxy target stays pinned to the authoring document even
/// when a repository-root sibling of the same name exists.
#[test]
fn resolve_proxy_target_explicit_stays_source_relative() {
    let repo = tempfile::tempdir().unwrap();
    let source = repo.path().join("prompts/run.md");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "---\n---\n").unwrap();
    std::fs::write(repo.path().join("plan.md"), "---\n---\n").unwrap();
    let source_copy = repo.path().join("prompts/plan.md");
    std::fs::write(&source_copy, "---\n---\n").unwrap();

    let resolved = resolve_proxy_target("./plan.md", &source, Some(repo.path())).unwrap();
    assert_eq!(resolved, source_copy);
}

/// D6: a nested proxy anchors on the *proxied* document. Resolving a bare
/// sibling reference against document B finds B's own sibling, never A's —
/// proving provenance follows the `source_path` argument the swap installs.
#[test]
fn resolve_proxy_target_nested_provenance_follows_the_target_document() {
    let repo = tempfile::tempdir().unwrap();
    // Document A lives in `a/`; document B (the proxied target) lives in `b/`.
    let doc_a = repo.path().join("a/run.md");
    std::fs::create_dir_all(doc_a.parent().unwrap()).unwrap();
    std::fs::write(&doc_a, "---\n---\n").unwrap();
    let doc_b = repo.path().join("b/target.md");
    std::fs::create_dir_all(doc_b.parent().unwrap()).unwrap();
    std::fs::write(&doc_b, "---\n---\n").unwrap();
    // `sibling.md` exists only next to B.
    let b_sibling = repo.path().join("b/sibling.md");
    std::fs::write(&b_sibling, "---\n---\n").unwrap();

    // A nested proxy authored *by B* resolves against B's directory.
    let resolved = resolve_proxy_target("./sibling.md", &doc_b, Some(repo.path())).unwrap();
    assert_eq!(resolved, b_sibling);

    // The same reference anchored on A cannot see B's sibling — confirming the
    // source argument, not a leaked original, drives resolution.
    let err = resolve_proxy_target("./sibling.md", &doc_a, Some(repo.path())).unwrap_err();
    assert!(matches!(
        err,
        crate::harness::HarnessError::PathResolutionFailed { .. }
    ));
}

/// The source document's map selects the proxy target, and the target, a
/// document of its own, resolves the same reference under the map it
/// captured. The maps are supplied; the process environment is never read.
#[test]
fn a_proxy_target_reference_resolves_under_the_map_of_the_document_that_authors_it() {
    const ROOT: &str = "LIFECYCLE_DOCUMENT_ROOT";
    assert!(std::env::var_os(ROOT).is_none(), "the process must not carry {ROOT}");
    let request = tempfile::tempdir().unwrap();
    let request_dir = biscuit_file::canonicalize_simplified(request.path()).unwrap();
    let source = request_dir.join("source/run.md");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "---\n---\n").unwrap();
    for dir in ["a", "b"] {
        std::fs::create_dir_all(request_dir.join(dir)).unwrap();
        std::fs::write(request_dir.join(dir).join("target.md"), "---\n---\n").unwrap();
    }
    let map = |dir: &str| {
        crate::invocation_context::DocumentEnvironment::from_iter([(
            ROOT,
            request_dir.join(dir).display().to_string(),
        )])
    };
    let snapshot = darkmatter::markdown::compose::RequestSnapshot::new(&request_dir)
        .with_home(Some(request_dir.join("home")))
        .with_env(map("a").vars().clone());
    let launch = crate::invocation_context::InvocationContext::capture(&snapshot).unwrap();
    let reference = format!("{{{{{ROOT}}}}}/target.md");
    let resolve = |view: &crate::invocation_context::InvocationContext| {
        let context = view.derive_source(&source).unwrap();
        super::resolve_proxy_target(&reference, &source, context.file_resolution_context())
            .unwrap()
    };

    let target = launch.enter_document(map("b"));

    assert_eq!(resolve(&launch), request_dir.join("a/target.md"));
    assert_eq!(resolve(&target), request_dir.join("b/target.md"));
    assert_eq!(
        resolve(&launch),
        request_dir.join("a/target.md"),
        "entering the target leaves the source's map unchanged"
    );
}

/// A `{{VAR}}`-interpolated target with an unset variable surfaces the typed
/// `FileReferenceUnresolvable` diagnostic rather than a missing-target no-match.
#[test]
fn resolve_proxy_target_unset_interpolation_variable_is_typed() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("run.md");
    std::fs::write(&source, "---\n---\n").unwrap();

    let err = resolve_proxy_target(
        "{{DEFINITELY_UNSET_PROXY_VAR}}/x.md",
        &source,
        Some(dir.path()),
    )
    .unwrap_err();
    assert!(
        matches!(
            err,
            crate::harness::HarnessError::FileReferenceUnresolvable { .. }
        ),
        "unexpected variant: {err:?}"
    );
}

#[cfg(unix)]
#[test]
fn proxy_handoff_allowed_rejects_the_same_document_under_a_symlinked_spelling() {
    // The launch directory arrives in its physical spelling while the entry
    // document keeps the spelling it was invoked with; a self-proxy between the
    // two must still be a cycle.
    let fixture = tempfile::TempDir::new().unwrap();
    let physical = fixture.path().join("physical");
    std::fs::create_dir_all(&physical).unwrap();
    std::fs::write(physical.join("doc.md"), "doc").unwrap();
    let linked = fixture.path().join("linked");
    std::os::unix::fs::symlink(&physical, &linked).unwrap();

    assert!(!proxy_handoff_allowed(
        &[linked.join("doc.md")],
        &physical.join("doc.md")
    ));
    assert!(proxy_handoff_allowed(
        &[linked.join("doc.md")],
        &physical.join("other.md")
    ));
}

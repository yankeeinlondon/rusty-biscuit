//! The lazy `current` root through the real compose pipeline
//! (AC27, AC31, AC32, and the Darkmatter-owned half of AC28/AC36).
//!
//! Every test drives a controlled in-process refresh capability, so nothing
//! here depends on the host's repository, branch, or clock. The two halves of
//! the Q2 memo scope are told apart by a provider whose every observation
//! differs: reads that agree happened inside one expression evaluation, and
//! reads that differ happened in separate ones.

use std::sync::Arc;

use super::*;

use crate::markdown::compose::context::current::test_support::{ScriptedRefresh, SequenceRefresh};
use crate::markdown::compose::expression::ExpressionError;

/// Options whose only refresh capability is `provider`, over a pinned context.
///
/// The context authority stays caller-supplied so no ambient refresh is
/// installed behind the scripted one.
fn options(provider: Arc<dyn crate::markdown::compose::CurrentProvider>) -> ComposeOptions {
    ComposeOptions::new_with_context(ComposeContext::fixed_for_testing_with([(
        "branch",
        serde_json::json!("captured-branch"),
    )]))
    .with_current_provider(provider)
}

fn compose(document: &str, options: ComposeOptions) -> (Markdown, ComposeReport) {
    Markdown::from(document)
        .compose_with(&crate::markdown::compose::test_request(options))
        .unwrap_or_else(|error| panic!("compose must succeed: {error}"))
}

fn compose_error(document: &str, options: ComposeOptions) -> MarkdownError {
    Markdown::from(document)
        .compose_with(&crate::markdown::compose::test_request(options))
        .expect_err("compose must fail")
}

/// AC27: one expression's repeated reads agree, and the next expression
/// observes the fact afresh — proven in both directions inside one compose.
#[test]
fn the_memo_scope_is_one_expression_evaluation() {
    let provider = SequenceRefresh::new("branch");
    let (composed, _) = compose(
        "one span: {{ current.branch == current.branch ? current.branch : 'DIFFERED' }}\n",
        options(provider.clone()),
    );

    assert_eq!(
        composed.content().trim(),
        "one span: observation-1",
        "three reads in one span must share one observation",
    );
    assert_eq!(provider.observations(), 1);

    // A second span is a second expression evaluation, so it refreshes. Body
    // interpolation rewrites spans right to left, which is why this compares
    // the two renderings rather than pinning an observation number to a side.
    let provider = SequenceRefresh::new("branch");
    let (composed, _) = compose(
        "left={{ current.branch }} right={{ current.branch }}\n",
        options(provider.clone()),
    );

    let rendered = composed.content().trim().to_string();
    assert!(
        rendered.contains("left=observation-") && rendered.contains("right=observation-"),
        "{rendered}",
    );
    assert!(
        rendered.contains("observation-1") && rendered.contains("observation-2"),
        "two spans must observe the fact twice: {rendered}",
    );
    assert_eq!(provider.observations(), 2);
}

/// AC27: the eager snapshot never moves while the lazy root does.
#[test]
fn ctx_stays_at_the_capture_while_current_refreshes() {
    let provider = SequenceRefresh::new("branch");
    let (composed, _) = compose(
        "eager: {{ ctx.branch }} then {{ ctx.branch }}\n\nlazy: {{ current.branch }} then {{ current.branch }}\n",
        options(provider.clone()),
    );

    let composed = composed.content().to_string();
    assert!(
        composed.contains("eager: captured-branch then captured-branch"),
        "the eager snapshot never moves: {composed}",
    );
    assert!(
        composed.contains("observation-1") && composed.contains("observation-2"),
        "the lazy root refreshed between the two spans: {composed}",
    );
}

/// AC27: the roots resolve on every Darkmatter expression surface —
/// frontmatter, body, and a page-block `when=` condition.
#[test]
fn every_expression_surface_resolves_the_lazy_roots() {
    let provider = ScriptedRefresh::new([
        ("branch", serde_json::json!("release")),
        ("os", serde_json::json!("macos")),
    ]);
    let (composed, _) = compose(
        "---\nfrom_frontmatter: '{{ current.branch }}'\n---\n\
         body {{ current.os }}\n\
         ::block when=\"current.branch == 'release'\"\nshipped\n::end-block\n",
        options(provider.clone()),
    );

    assert_eq!(
        composed.frontmatter().as_map().get("from_frontmatter"),
        Some(&serde_json::json!("release")),
    );
    assert!(composed.content().contains("body macos"), "{}", composed.content());
    assert!(composed.content().contains("shipped"), "{}", composed.content());
    // Every surface reached the provider; none of them answered from `ctx`.
    assert!(provider.calls().contains(&"branch".to_string()));
    assert!(provider.calls().contains(&"os".to_string()));
}

/// AC31: an unreached lazy reference observes nothing. A document that names
/// `current.branch` never asks the provider for the expensive history key, and
/// an unchosen ternary branch never observes its operand.
#[test]
fn an_unreached_lazy_reference_observes_nothing() {
    let provider = ScriptedRefresh::new([
        ("branch", serde_json::json!("main")),
        ("recent_commits", serde_json::json!(["would be expensive"])),
    ]);
    let (composed, _) = compose(
        "{{ true ? current.branch : current.recent_commits }}\n",
        options(provider.clone()),
    );

    assert_eq!(composed.content().trim(), "main");
    assert_eq!(
        provider.calls(),
        ["branch"],
        "the unchosen branch's key must never be observed",
    );
}

/// AC31: a capability the invocation does not supply is `null` plus a
/// `PartialRuntimeCapture` warning — never a stale eager value, never a host
/// probe.
#[test]
fn a_missing_capability_fails_closed_with_a_typed_diagnostic() {
    let provider = ScriptedRefresh::new([("os", serde_json::json!("macos"))]);
    let (composed, report) = compose(
        "branch=[{{ current.branch }}] os=[{{ current.os }}]\n",
        options(provider.clone()),
    );

    assert_eq!(
        composed.content().trim(),
        "branch=[] os=[macos]",
        "an unsupplied capability must not fall back to the captured `ctx.branch`",
    );
    let partial: Vec<_> = report
        .warnings
        .iter()
        .filter(|warning| warning.message.contains("Partial runtime capture for current"))
        .collect();
    assert_eq!(partial.len(), 1, "{:?}", report.warnings);
    assert!(partial[0].message.contains("current.branch"), "{:?}", partial[0]);
}

/// A request that installs no capability at all still fails closed rather than
/// discovering the fact from the host.
#[test]
fn a_caller_supplied_request_without_a_provider_observes_nothing() {
    let options = ComposeOptions::new_with_context(ComposeContext::fixed_for_testing_with([(
        "branch",
        serde_json::json!("captured-branch"),
    )]));
    let (composed, report) = compose("branch=[{{ current.branch }}]\n", options);

    assert_eq!(composed.content().trim(), "branch=[]");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.message.contains("Partial runtime capture for current")),
        "{:?}",
        report.warnings,
    );
}

/// AC27: the removed nesting is an unknown path, not an alias for `ctx`.
#[test]
fn the_removed_nesting_fails_instead_of_aliasing_ctx() {
    let provider = ScriptedRefresh::new([("branch", serde_json::json!("main"))]);

    for document in [
        "{{ current.ctx.branch }}\n",
        "{{ current.env.HOME }}\n",
    ] {
        let error = compose_error(document, options(provider.clone()));
        assert!(
            error.to_string().contains("is not a member of the reserved"),
            "{document}: {error}",
        );
    }
}

/// A `current.*` reference adds no eager capture, so the group that would have
/// answered it stays uncaptured and `ctx.*` still reports the missing capture.
#[test]
fn a_lazy_reference_never_satisfies_or_creates_an_eager_requirement() {
    let provider = ScriptedRefresh::new([("repo_root", serde_json::json!("/lazy/root"))]);
    let (composed, _) = compose("{{ current.repo_root }}\n", options(provider.clone()));
    assert_eq!(composed.content().trim(), "/lazy/root");

    let error = compose_error("{{ current.repo_root }} {{ ctx.repo_root }}\n", options(provider));
    assert!(
        matches!(
            error.missing_runtime_context(),
            Some(ExpressionError::ContextNotCaptured { .. })
        ),
        "an eager read must still demand its capture: {error:?}",
    );
}

/// Request-owned identity is fixed for the request: `current` reads the same
/// captured value `ctx` does and never asks the provider for it.
#[test]
fn request_owned_identity_is_fixed_even_for_current() {
    let provider = ScriptedRefresh::new([
        ("cwd", serde_json::json!("/provider/should/not/answer")),
        ("branch", serde_json::json!("main")),
    ]);
    let context = ComposeContext::fixed_for_testing_with([("cwd", serde_json::json!("/launch"))]);
    let options = ComposeOptions::new_with_context(context).with_current_provider(provider.clone());

    let (composed, _) = compose("{{ ctx.cwd }} == {{ current.cwd }}\n", options);

    assert_eq!(composed.content().trim(), "/launch == /launch");
    assert!(provider.calls().is_empty(), "{:?}", provider.calls());
}

/// A reserved root cannot be registered as a global at all: subtree compose
/// refuses the registration before anything is evaluated, so neither the
/// global nor the request's provider is read.
#[test]
fn an_injected_global_cannot_shadow_a_reserved_root() {
    use crate::markdown::compose::expression::{BindingError, ExpressionError};
    use crate::markdown::compose::subtree::{InjectedGlobal, SubtreeCompose};
    use crate::markdown::types::MarkdownError;

    let provider = ScriptedRefresh::new([("branch", serde_json::json!("from-the-request"))]);
    let state = EffectiveStateBuilder::new()
        .with_context(ComposeContext::fixed_for_testing())
        .with_current_authority(
            crate::markdown::compose::CurrentAuthority::default().with_provider(provider.clone()),
        )
        .build()
        .unwrap();

    let error = SubtreeCompose::new(&serde_json::json!("{{ current.branch }}"), &state)
        .with_global(
            "current",
            InjectedGlobal::eager(serde_json::json!({ "branch": "from-the-global" })),
        )
        .compose()
        .expect_err("a reserved root is not a valid global");

    let MarkdownError::Interpolation { cause, .. } = &error else {
        panic!("expected a typed interpolation error, got {error:?}");
    };
    assert!(matches!(
        cause.as_ref(),
        ExpressionError::Binding(binding)
            if matches!(binding.as_ref(), BindingError::ReservedName { root } if root == "current")
    ));
    assert!(provider.calls().is_empty(), "{:?}", provider.calls());
}

/// A frontmatter key named `current` cannot shadow the reserved root either.
#[test]
fn a_frontmatter_key_cannot_shadow_a_reserved_root() {
    let provider = ScriptedRefresh::new([("branch", serde_json::json!("from-the-request"))]);
    let (composed, _) = compose(
        "---\ncurrent:\n  branch: from-the-frontmatter\n---\n{{ current.branch }}\n",
        options(provider),
    );

    assert_eq!(composed.content().trim(), "from-the-request");
}

/// AC32: pre-flight discovery walks the document's expressions but observes no
/// lazy fact, and reports the reachable reads as metadata instead.
#[test]
fn preflight_plans_the_lazy_reads_without_observing_them() {
    let provider = ScriptedRefresh::new([("branch", serde_json::json!("main"))]);
    let document: Markdown =
        "---\nb: '{{ current.branch }}'\n---\n{{ recent_commits(2) }}\n"
            .into();

    let report = document
        .compose_preflight(&crate::markdown::compose::test_request(options(provider.clone())))
        .expect("preflight must succeed");

    assert_eq!(report.deferred_context.current_keys().collect::<Vec<_>>(), ["branch"]);
    assert!(report.deferred_context.functions().any(|name| name == "recent_commits"));
    assert!(provider.calls().is_empty(), "preflight must observe nothing: {:?}", provider.calls());
}

/// `current_env` is an ordinary frontmatter property: a declared value wins
/// over the request's captured `env`, and `current_env.*` never reads `env`.
#[test]
fn current_env_is_an_ordinary_frontmatter_property() {
    let mut context = ComposeContext::fixed_for_testing();
    context.env_mut().insert("HOME".to_string(), "captured-home".to_string());

    let (composed, _) = compose(
        "---\ncurrent_env:\n  HOME: userland\n---\n[{{ current_env.HOME }}] [{{ env.HOME }}]\n",
        ComposeOptions::new_with_context(context),
    );

    assert_eq!(composed.content().trim(), "[userland] [captured-home]");
}

// ── The ambient provider's repository observation ───────────────────────────
//
// `md compose` (a `DarkmatterOwned` request) installs `AnchoredRefresh`. These
// cases run inside a purpose-built workspace repository so the repository facts
// have values, and read the capture work counters so "no rediscovery" is
// proven rather than inferred from timing. The counters are process-global:
// the deltas below are exact only because nextest runs each test in its own
// process, so no sibling's capture can land between a test's two readings.

mod ambient_repository {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;

    use super::*;

    use crate::markdown::compose::context::capture::{GIT_DISCOVERY_COUNT, REPOSITORY_DISCOVERY_COUNT};
    use crate::markdown::compose::context::current::CurrentScope;
    use crate::markdown::compose::CurrentAuthority;

    /// A two-package Cargo workspace under a fresh Git repository, anchored
    /// inside the `alpha` package so the current-package keys have values.
    fn workspace_repository() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        // Canonical so a File source under the anchor compares equal to the
        // discovered root on macOS, where the temp dir is a symlink.
        // `canonicalize_simplified`, not `canonicalize`: a verbatim `\\?\` spelling
        // on Windows would never compare equal to the discovered root.
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap().join("repo");
        write(&root, "Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"alpha/lib\", \"alpha/cli\"]\n");
        write(&root, "alpha/lib/Cargo.toml", "[package]\nname = \"alpha\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
        write(&root, "alpha/lib/src/lib.rs", "");
        write(&root, "alpha/cli/Cargo.toml", "[package]\nname = \"alpha-cli\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
        write(&root, "alpha/cli/src/main.rs", "fn main() {}\n");
        gix::init(&root).expect("initialize repository");
        let anchor = root.join("alpha").join("lib");
        (temp, anchor)
    }

    fn write(root: &Path, relative: &str, contents: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    /// Grows the workspace by a third member and names the repository through
    /// a remote, so both the topology and the `repo` metadata change on disk.
    fn change_repository_on_disk(anchor: &Path) {
        let root = anchor.parent().unwrap().parent().unwrap();
        write(root, "Cargo.toml", "[workspace]\nresolver = \"2\"\nmembers = [\"alpha/lib\", \"alpha/cli\", \"gamma\"]\n");
        write(root, "gamma/Cargo.toml", "[package]\nname = \"gamma\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
        write(root, "gamma/src/lib.rs", "");
        let config = root.join(".git").join("config");
        let mut contents = std::fs::read_to_string(&config).unwrap();
        contents.push_str("[remote \"origin\"]\n\turl = https://github.com/acme/widget.git\n");
        std::fs::write(config, contents).unwrap();
    }

    /// A Darkmatter-owned request built through the older constructors, with
    /// no embedder-supplied refresh capability: its observation is fixed by
    /// the root pipeline entry rather than at creation.
    fn darkmatter_owned(anchor: &Path, document: &str) -> ComposeOptions {
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(anchor, document))
            .with_context_authority(ContextAuthority::DarkmatterOwned)
    }

    /// `(root discoveries, topology walks)` so far in this process.
    fn discovery_counts() -> (usize, usize) {
        (
            GIT_DISCOVERY_COUNT.load(Ordering::Relaxed),
            REPOSITORY_DISCOVERY_COUNT.load(Ordering::Relaxed),
        )
    }

    /// One expression's read of `path` through `scope`.
    fn read(scope: &CurrentScope, context: &ComposeContext, path: &str) -> Option<serde_json::Value> {
        scope.begin_expression_scope();
        scope.resolve(path, context).unwrap().unwrap()
    }

    /// A `string[]` value as a sorted list: `ctx.packages` promises the set of
    /// package names, not the order the topology walk met them in.
    fn sorted_names(value: Option<&serde_json::Value>) -> Vec<String> {
        let mut names: Vec<String> = value
            .and_then(serde_json::Value::as_array)
            .unwrap_or_else(|| panic!("a string array, got {value:?}"))
            .iter()
            .map(|name| name.as_str().unwrap().to_string())
            .collect();
        names.sort();
        names
    }

    /// Repository facts a Darkmatter-owned request captured eagerly answer
    /// `current.*` from that observation: several separate expressions read
    /// the root, the topology, and the current package with zero rediscovery,
    /// and every value equals its `ctx.*` twin.
    #[test]
    fn repository_facts_read_the_request_observation_without_rediscovery() {
        let (_temp, anchor) = workspace_repository();
        // Separate paragraphs: cleanup joins single-newline prose lines.
        let document = "eager: {{ ctx.repo_root }} | {{ ctx.packages }} | {{ ctx.current_package }} | {{ ctx.is_monorepo }}\n\n\
                        lazy: {{ current.repo_root }} | {{ current.packages }} | {{ current.current_package }} | {{ current.is_monorepo }}\n\n\
                        again: {{ current.repo_root }}\n";
        let options = darkmatter_owned(&anchor, document);
        assert!(options.context().capture_requirements().contains(ContextGroup::Repo));

        let before = discovery_counts();
        let (composed, report) = compose(document, options);

        assert_eq!(
            discovery_counts(),
            before,
            "a Repo-group `current.*` read must neither rediscover the root nor rewalk the topology",
        );
        let lines: Vec<&str> = composed.content().lines().filter(|line| !line.is_empty()).collect();
        assert_eq!(lines.len(), 3, "{}", composed.content());
        let eager = lines[0].strip_prefix("eager: ").unwrap();
        let lazy = lines[1].strip_prefix("lazy: ").unwrap();
        assert_eq!(lazy, eager, "`current` must mirror `ctx` for every repository fact");
        assert!(
            eager.contains("alpha-cli") && eager.ends_with("alpha | true"),
            "the fixture must give the facts values, or the equality is vacuous: {eager}",
        );
        let root = eager.split(" | ").next().unwrap();
        assert!(root.ends_with("/repo"), "{root}");
        assert_eq!(lines[2], format!("again: {root}"));
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }

    /// Changing the repository on disk mid-request — a new workspace member and
    /// a remote that names the repository — does not move `current.repo`,
    /// `current.repo_root`, or `current.packages`, while a mutable key observed
    /// through the same provider still refreshes at the anchor.
    #[test]
    fn repository_facts_hold_while_mutable_facts_refresh_after_on_disk_changes() {
        let (_temp, anchor) = workspace_repository();
        let context = ComposeContext::capture_for_content(&anchor, "{{ ctx.packages }}");
        let scope = CurrentScope::new(CurrentAuthority::default().with_ambient_refresh(&context));

        let packages = read(&scope, &context, "current.packages");
        let root = read(&scope, &context, "current.repo_root");
        assert_eq!(sorted_names(packages.as_ref()), ["alpha", "alpha-cli"]);
        assert_eq!(read(&scope, &context, "current.repo"), Some(serde_json::Value::Null));
        // Nothing is committed in the fixture, so every file is untracked; the
        // mutable fact under test is whether a file added later shows up.
        let untracked_before = read(&scope, &context, "current.untracked_files").unwrap();
        assert!(!untracked_before.to_string().contains("scratch.md"), "{untracked_before}");

        change_repository_on_disk(&anchor);
        std::fs::write(anchor.join("scratch.md"), "untracked\n").unwrap();

        // The change is real: a fresh observation sees all of it.
        let fresh = ComposeContext::capture_for_content(&anchor, "{{ ctx.packages }} {{ ctx.repo }}");
        assert_eq!(sorted_names(fresh.get("packages")), ["alpha", "alpha-cli", "gamma"]);
        assert_eq!(fresh.get("repo"), Some(&serde_json::json!("widget")));

        let discoveries = discovery_counts();
        assert_eq!(read(&scope, &context, "current.packages"), packages);
        assert_eq!(read(&scope, &context, "current.repo_root"), root);
        assert_eq!(read(&scope, &context, "current.repo"), Some(serde_json::Value::Null));
        assert_eq!(discovery_counts(), discoveries, "the retained observation answers without discovery");

        let untracked = read(&scope, &context, "current.untracked_files").unwrap();
        assert!(
            untracked.as_array().unwrap().iter().any(|path| path.as_str().unwrap().ends_with("scratch.md")),
            "a mutable key must still observe the anchor now: {untracked}",
        );
    }

    /// A request that never captured the `Repo` group eagerly discovers it
    /// once, at the retained anchor, and every later `Repo`-group read of the
    /// request — across expressions and across the providers the request
    /// builds — answers from that one observation. The count covers the whole
    /// compose, so the file-resolution snapshot must project that same
    /// observation rather than discover its own.
    #[test]
    fn a_request_that_never_captured_repo_discovers_it_once() {
        let (_temp, anchor) = workspace_repository();
        let document = "a={{ current.packages }}\nb={{ current.repo_root }}\nc={{ current.current_package }}\n";
        let options = darkmatter_owned(&anchor, document);
        assert!(!options.context().capture_requirements().contains(ContextGroup::Repo));

        let (roots, walks) = discovery_counts();
        let (composed, report) = compose(document, options);

        assert_eq!(
            discovery_counts(),
            (roots + 1, walks + 1),
            "three Repo-group expressions must cost exactly one discovery",
        );
        assert!(composed.content().contains("alpha-cli") && composed.content().contains("c=alpha"), "{}", composed.content());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);

        // The pipeline builds a fresh provider per resolution context; the
        // observation is shared through the request's authority, so a later
        // provider answers from the one the request established even after
        // the repository changed on disk.
        let context = ComposeContext::capture_for_content(&anchor, "no eager references");
        let authority = CurrentAuthority::default();
        authority.establish_ambient_repository(&context);
        let first = CurrentScope::new(authority.with_ambient_refresh(&context));
        let packages = read(&first, &context, "current.packages");
        assert_eq!(sorted_names(packages.as_ref()), ["alpha", "alpha-cli"]);

        change_repository_on_disk(&anchor);
        let discoveries = discovery_counts();
        let second = CurrentScope::new(authority.with_ambient_refresh(&context));
        assert_eq!(read(&second, &context, "current.packages"), packages);
        assert_eq!(discovery_counts(), discoveries, "a later provider reuses the request's observation");
    }

    /// A root document and its `::file` child written under `anchor`, so the
    /// request has an on-disk source for transclusion and validation.
    fn write_documents(anchor: &Path, root: &str, child: &str) -> PathBuf {
        let root_path = anchor.join("root.md");
        std::fs::write(&root_path, root).unwrap();
        std::fs::write(anchor.join("child.md"), child).unwrap();
        root_path
    }

    /// The three repository facts the request must hold at their
    /// request-creation values: no remote yet, the two-member topology.
    fn assert_request_start_values(rendered: &str) {
        assert!(rendered.contains("repo=[]"), "`current.repo` must be the request-start value (no remote yet): {rendered}");
        assert!(!rendered.contains("gamma"), "`current.packages` must be the request-start topology: {rendered}");
        assert!(rendered.contains("alpha-cli"), "{rendered}");
    }

    /// The change made by [`change_repository_on_disk`] is visible to a new
    /// observation, so holding the old values is a property of the request,
    /// not of the fixture.
    fn assert_change_is_real(anchor: &Path) {
        let fresh = ComposeContext::capture_for_content(anchor, "{{ ctx.packages }} {{ ctx.repo }}");
        assert_eq!(fresh.get("repo"), Some(&serde_json::json!("widget")));
        assert!(sorted_names(fresh.get("packages")).contains(&"gamma".to_string()));
    }

    /// D3 through the public request boundary: `ComposeOptions::for_document`
    /// observes the repository once, at creation. The repository's metadata
    /// and topology then change on disk before anything is evaluated, and
    /// every phase `md compose` runs with the same options — reference
    /// validation, pre-flight, compose, and a second compose — answers every
    /// lazy repository read with the creation-time observation at zero
    /// further discovery. No private setup call stands in for the boundary.
    #[test]
    fn the_observation_is_fixed_at_request_creation() {
        let (_temp, anchor) = workspace_repository();
        let document = "repo=[{{ current.repo }}] packages={{ current.packages }} root={{ current.repo_root }}\n";
        let root_path = write_documents(&anchor, document, "");
        let markdown = Markdown::try_from(root_path.as_path()).unwrap();

        let (roots, walks) = discovery_counts();
        let options = ComposeOptions::for_document(&anchor, &markdown).with_source_file(&root_path);
        assert_eq!(discovery_counts(), (roots + 1, walks + 1), "creating the request observes exactly once");
        assert!(!options.context().capture_requirements().contains(ContextGroup::Repo));

        change_repository_on_disk(&anchor);
        assert_change_is_real(&anchor);
        let discoveries = discovery_counts();

        use crate::markdown::reference::ReferenceGraphOptions;
        use crate::markdown::reference::validate::ReferenceValidationOptions;
        let validation = markdown
            .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&crate::markdown::compose::test_request(options.clone()))))
            .unwrap();
        assert!(validation.issues.is_empty(), "{:?}", validation.issues);
        let preflight = markdown.compose_preflight(&crate::markdown::compose::test_request(options.clone())).unwrap();
        assert_eq!(preflight.deferred_context.current_keys().count(), 3, "{:?}", preflight.deferred_context);
        let (composed, report) = compose(document, options.clone());
        let (again, _) = compose(document, options);

        assert_eq!(discovery_counts(), discoveries, "no phase may rediscover the root or rewalk the topology");
        assert_request_start_values(composed.content());
        assert_eq!(again.content(), composed.content(), "a later phase of the request reads the same observation");
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }

    /// Approves every command and, while doing so, changes the repository on
    /// disk: the mutation lands inside the frontmatter shell stage, after the
    /// request was created and before transclusion runs.
    struct MutatingApproval {
        anchor: PathBuf,
        mutations: std::sync::atomic::AtomicUsize,
    }

    impl crate::markdown::compose::shell_expansion::types::ShellApprovalHandler for MutatingApproval {
        fn approve(
            &self,
            _request: crate::markdown::compose::shell_expansion::types::ShellApprovalRequest,
        ) -> Result<
            crate::markdown::compose::shell_expansion::types::ShellApprovalDecision,
            crate::markdown::compose::shell_expansion::types::ShellExpansionError,
        > {
            change_repository_on_disk(&self.anchor);
            self.mutations.fetch_add(1, Ordering::Relaxed);
            Ok(crate::markdown::compose::shell_expansion::types::ShellApprovalDecision::AllowOnce)
        }
    }

    /// D3 for a descendant-only reader: the root names no repository fact and
    /// only its transcluded child reads `current.repo`, `current.repo_root`,
    /// and `current.packages`. The repository changes during the root's
    /// frontmatter shell stage, well before the child is composed; the child
    /// still observes the request-creation values, and neither the root's
    /// stages nor the child pipeline discover anything after the request was
    /// created. A child pipeline never establishes request state.
    #[test]
    fn a_child_reads_the_observation_fixed_at_request_creation() {
        use crate::markdown::compose::shell_expansion::types::ShellExpansionOptions;

        let (_temp, anchor) = workspace_repository();
        let policy = tempfile::tempdir().unwrap();
        let root = "---\nmarker: \"$(echo mutated)\"\n---\nroot {{ marker }}\n\n::file child.md\n";
        let child = "repo=[{{ current.repo }}] packages={{ current.packages }} root={{ current.repo_root }}\n";
        let root_path = write_documents(&anchor, root, child);
        let markdown = Markdown::try_from(root_path.as_path()).unwrap();
        let approval = Arc::new(MutatingApproval { anchor: anchor.clone(), mutations: Default::default() });

        let (roots, walks) = discovery_counts();
        let options = ComposeOptions::for_document(&anchor, &markdown)
            .with_source_file(&root_path)
            .with_config_snapshot(crate::markdown::compose::shell_expansion::test_shell_config(policy.path(), &[])).with_shell(ShellExpansionOptions {
                approval_handler: Some(approval.clone()),
                ..Default::default()
            });
        assert_eq!(discovery_counts(), (roots + 1, walks + 1), "creating the request observes exactly once");
        let discoveries = discovery_counts();

        let (composed, report) = compose(root, options);

        assert_eq!(approval.mutations.load(Ordering::Relaxed), 1, "the shell stage must have run the mutation");
        assert_eq!(discovery_counts(), discoveries, "neither the root's stages nor the child pipeline may discover");
        assert!(composed.content().contains("root mutated"), "the mutation preceded transclusion: {}", composed.content());
        assert_request_start_values(composed.content());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert_change_is_real(&anchor);
    }

    /// The fallback boundary: a Darkmatter-owned request built through the
    /// older constructors is fixed at the root pipeline entry, before any
    /// stage runs, even when only a transcluded child reads the repository.
    /// The child pipeline itself performs no discovery.
    #[test]
    fn an_older_constructor_request_is_fixed_at_the_root_entry_not_by_the_child() {
        let (_temp, anchor) = workspace_repository();
        let root = "root only\n\n::file child.md\n";
        let child = "packages={{ current.packages }} root={{ current.repo_root }}\n";
        let root_path = write_documents(&anchor, root, child);
        let options = darkmatter_owned(&anchor, root).with_source_file(&root_path);
        assert!(!options.context().capture_requirements().contains(ContextGroup::Repo));

        let (roots, walks) = discovery_counts();
        let (composed, report) = compose(root, options);

        assert_eq!(
            discovery_counts(),
            (roots + 1, walks + 1),
            "the root entry observes once for the whole request; the child adds nothing",
        );
        assert!(composed.content().contains("alpha-cli"), "{}", composed.content());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }
}

/// A host's extension of `current` through the real pipeline: the catalog
/// selected with `with_global_catalog` admits its members on every surface
/// and in a transcluded child, and only the provider answers them.
mod extended_current {
    use std::sync::Arc;

    use super::*;
    use crate::markdown::compose::context::current::test_support::{ScriptedRefresh, pid_catalog};

    fn extended(provider: Arc<ScriptedRefresh>) -> ComposeOptions {
        options(provider).with_global_catalog(pid_catalog())
    }

    /// A misspelled extension member and the removed nesting fail under the
    /// code the editor reports for them, in a body span and in a `when=`
    /// condition alike, and the message names the host's additions beside
    /// the `ctx` variables and keeps the no-nesting hint.
    #[test]
    fn an_unknown_member_fails_under_its_own_code_on_every_surface() {
        use crate::markdown::compose::expression::UNKNOWN_CURRENT_MEMBER_CODE;
        use crate::markdown::compose::report_diagnostics::error_diagnostics;

        for path in ["current.claudine_pidd", "current.ctx.cwd"] {
            for document in [
                format!("{{{{ {path} }}}}\n"),
                format!("::block when=\"{path} == null\"\nx\n::end-block\n"),
            ] {
                let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
                let error = compose_error(&document, extended(provider));

                let message = error.to_string();
                assert!(
                    message.contains(&format!(
                        "`{path}` is not a member of the reserved `current` root: `current` holds the `ctx` \
                         variables by name, plus any members the selected host adds, so there is no \
                         `current.ctx.*` or `current.env.*` nesting"
                    )),
                    "{document}: {message}"
                );
                let codes: Vec<String> = error_diagnostics(&error).into_iter().map(|record| record.code).collect();
                assert_eq!(codes, [UNKNOWN_CURRENT_MEMBER_CODE], "{document}: {message}");
            }
        }
    }

    #[test]
    fn every_surface_reads_an_extension_member_from_the_provider() {
        let provider = ScriptedRefresh::new([
            ("claudine_pid", serde_json::json!(4242)),
            ("agent_pid", serde_json::Value::Null),
        ]);
        let (composed, report) = compose(
            "---\npid: '{{ current.claudine_pid }}'\n---\n\
             body {{ current.claudine_pid }} child=[{{ current.agent_pid }}]\n\
             ::block when=\"current.agent_pid == null\"\nno child yet\n::end-block\n",
            extended(provider.clone()),
        );

        assert_eq!(composed.frontmatter().as_map().get("pid"), Some(&serde_json::json!(4242)));
        assert!(composed.content().contains("body 4242 child=[]"), "{}", composed.content());
        assert!(composed.content().contains("no child yet"), "{}", composed.content());
        assert!(report.warnings.is_empty(), "an observed null is no partial capture: {:?}", report.warnings);
        assert!(provider.calls().iter().all(|key| key == "claudine_pid" || key == "agent_pid"), "{:?}", provider.calls());
    }

    #[test]
    fn without_the_catalog_an_extension_member_is_an_unknown_path() {
        let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
        let error = compose_error("{{ current.claudine_pid }}\n", options(provider.clone()));
        assert!(error.to_string().contains("current.claudine_pid"), "{error}");
        assert!(provider.calls().is_empty(), "{:?}", provider.calls());
    }

    #[test]
    fn bare_current_names_the_extension_members_and_observes_nothing() {
        let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
        let (composed, _) = compose("{{ keys(current) }}\n", extended(provider.clone()));
        assert!(composed.content().contains("claudine_pid") && composed.content().contains("agent_pid"), "{}", composed.content());
        assert!(provider.calls().is_empty(), "{:?}", provider.calls());
    }

    #[test]
    fn a_transcluded_child_reads_under_the_selected_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let root = "root\n\n::file child.md\n";
        std::fs::write(dir.path().join("root.md"), root).unwrap();
        std::fs::write(dir.path().join("child.md"), "child {{ current.claudine_pid }}\n").unwrap();
        let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);

        let (composed, report) = compose(root, extended(provider).with_source_file(dir.path().join("root.md")));

        assert!(composed.content().contains("child 4242"), "{}", composed.content());
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }

    /// The call check types the selected catalog's members, so a number
    /// passed where no conversion applies is refused before the provider is
    /// asked; a numeric use is accepted.
    #[test]
    fn the_call_check_rejects_a_misused_member_before_any_read() {
        let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
        let error = compose_error("{{ keys(current.claudine_pid) }}\n", extended(provider.clone()));
        let rejected = error.rejected_call().expect("a call-check rejection");
        assert_eq!(rejected.function, "keys", "{error}");
        assert!(provider.calls().is_empty(), "rejected before evaluation: {:?}", provider.calls());

        let (composed, _) = compose("{{ min(current.claudine_pid, 5) }}\n", extended(provider));
        assert_eq!(composed.content().trim(), "5");
    }

    /// The evaluator's half of the selector boundary the checker types: the
    /// dotted path, parenthesized or not, reads the live member, while a
    /// member or bracket step on bare `current` reads the key listing's
    /// `null` placeholder without asking the provider, for a built-in
    /// member as for an extension member.
    #[test]
    fn only_the_dotted_path_reads_a_live_member() {
        let provider = ScriptedRefresh::new([
            ("claudine_pid", serde_json::json!(4242)),
            ("branch", serde_json::json!("live-branch")),
        ]);
        let (composed, report) = compose(
            "dotted={{ current.claudine_pid }} paren={{ (current.claudine_pid) }} \
             bracket=[{{ current['claudine_pid'] }}] base=[{{ (current).claudine_pid }}] \
             branch={{ current.branch }} branch_bracket=[{{ current['branch'] }}] \
             unknown=[{{ current['nope'] }}]\n",
            extended(provider.clone()),
        );
        assert_eq!(
            composed.content().trim(),
            "dotted=4242 paren=4242 bracket=[] base=[] branch=live-branch branch_bracket=[] unknown=[]",
        );
        assert!(report.warnings.is_empty(), "a placeholder read is no partial capture: {:?}", report.warnings);
        let mut calls = provider.calls();
        calls.sort();
        assert_eq!(calls, ["branch", "claudine_pid", "claudine_pid"], "only the dotted reads observe");
    }

    /// The same boundary in frontmatter and in a transcluded child.
    #[test]
    fn frontmatter_and_a_child_read_the_placeholder_through_a_step() {
        let dir = tempfile::tempdir().unwrap();
        let root = "---\ndotted: '{{ current.claudine_pid }}'\nbracket: '{{ current[\"claudine_pid\"] }}'\n---\n::file child.md\n";
        std::fs::write(dir.path().join("root.md"), root).unwrap();
        std::fs::write(
            dir.path().join("child.md"),
            "child dotted={{ current.claudine_pid }} base=[{{ (current).claudine_pid }}]\n",
        )
        .unwrap();
        let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
        let (composed, _) = compose(root, extended(provider).with_source_file(dir.path().join("root.md")));
        let frontmatter = composed.frontmatter().as_map();
        assert_eq!(frontmatter.get("dotted"), Some(&serde_json::json!(4242)));
        assert_eq!(frontmatter.get("bracket"), Some(&serde_json::Value::Null));
        assert!(composed.content().contains("child dotted=4242 base=[]"), "{}", composed.content());
    }

    /// The placeholder's `null` is what the call check sees, so a numeric
    /// call on it is refused before anything is read, as its evaluation
    /// would fail.
    #[test]
    fn the_call_check_types_a_placeholder_read_as_null() {
        for call in ["min(current['claudine_pid'], 5)", "min((current).claudine_pid, 5)"] {
            let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
            let error = compose_error(&format!("{{{{ {call} }}}}\n"), extended(provider.clone()));
            let rejected = error.rejected_call().unwrap_or_else(|| panic!("{call}: {error}"));
            assert_eq!(rejected.function, "min", "{error}");
            assert!(provider.calls().is_empty(), "{call}: {:?}", provider.calls());
        }
        let provider = ScriptedRefresh::new([("claudine_pid", serde_json::json!(4242))]);
        let (composed, _) = compose("[{{ keys(current['claudine_pid']) }}]\n", extended(provider));
        assert_eq!(composed.content().trim(), "[[]]", "keys of the placeholder null lists nothing");
    }

    #[test]
    fn the_selected_catalog_is_the_options_catalog() {
        let options = ComposeOptions::new();
        assert!(options.global_catalog().is_none());
        let options = options.with_global_catalog(pid_catalog());
        let catalog = options.global_catalog().expect("the selected catalog");
        assert!(catalog.current_member("claudine_pid").is_some());
        assert!(options.clone().global_catalog().is_some(), "a clone keeps the selection");
    }
}

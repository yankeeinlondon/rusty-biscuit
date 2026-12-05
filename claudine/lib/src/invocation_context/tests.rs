use std::fs;
use std::process::Command;

use tempfile::TempDir;

use super::*;

fn init_repo(root: &Path) {
    Command::new("git")
        .args(["init", "--initial-branch=main"])
        .current_dir(root)
        .output()
        .expect("initialize git fixture");
}

fn write_workspace(root: &Path) {
    fs::create_dir_all(root.join("area/pkg")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"area/pkg\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    fs::write(
        root.join("area/pkg/Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
}

struct ProcessStateGuard {
    cwd: PathBuf,
    home: Option<std::ffi::OsString>,
    marker: Option<std::ffi::OsString>,
}

impl Drop for ProcessStateGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.cwd);
        unsafe {
            match self.home.take() {
                Some(value) => std::env::set_var("HOME", value),
                None => std::env::remove_var("HOME"),
            }
            match self.marker.take() {
                Some(value) => std::env::set_var("CLAUDINE_INVOCATION_CONTEXT_TEST", value),
                None => std::env::remove_var("CLAUDINE_INVOCATION_CONTEXT_TEST"),
            }
        }
    }
}

#[test]
fn one_launch_observation_projects_every_existing_context() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let before = invocation.work_snapshot();
    let file_resolution = invocation.launch_file_resolution_context();
    let launch = invocation.launch_context();
    let workspace = invocation.launch_workspace_context(None);
    let environment = invocation.environment_context();
    let after = invocation.work_snapshot();

    assert_eq!(file_resolution.cwd(), fixture.path());
    // `LaunchContext` canonicalizes every path it projects so search-dir
    // dedup compares one form — in the legacy (dunce-simplified) spelling,
    // never verbatim; the authored roots below are unaffected.
    let canonical_fixture = biscuit_file::canonicalize_simplified(fixture.path()).unwrap();
    assert_eq!(launch.repo_root.as_deref(), Some(canonical_fixture.as_path()));
    assert_eq!(workspace.repo_root.as_deref(), Some(fixture.path()));
    assert_eq!(environment.git.as_ref().map(|git| git.repo_root.as_path()), Some(fixture.path()));
    assert_eq!(after.git_root_discoveries, before.git_root_discoveries);
    assert_eq!(after.topology_probes, before.topology_probes);
}

#[test]
#[serial_test::serial(cwd, env)]
fn captured_process_state_is_immutable_for_later_projections() {
    let launch = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    let source = launch.path().join("prompt.md");
    fs::write(&source, "prompt").unwrap();
    let guard = ProcessStateGuard {
        cwd: std::env::current_dir().unwrap(),
        home: std::env::var_os("HOME"),
        marker: std::env::var_os("CLAUDINE_INVOCATION_CONTEXT_TEST"),
    };
    unsafe {
        std::env::set_var("CLAUDINE_INVOCATION_CONTEXT_TEST", "captured");
    }
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), launch.path()).unwrap();
    let captured_home = invocation.home_dir().map(Path::to_path_buf);

    std::env::set_current_dir(elsewhere.path()).unwrap();
    unsafe {
        std::env::set_var("HOME", elsewhere.path());
        std::env::set_var("CLAUDINE_INVOCATION_CONTEXT_TEST", "mutated");
    }
    let derived = invocation.derive_source(Path::new("prompt.md")).unwrap();

    assert_eq!(derived.source_path(), source);
    assert_eq!(invocation.home_dir(), captured_home.as_deref());
    assert_eq!(
        invocation.environment().get("CLAUDINE_INVOCATION_CONTEXT_TEST").map(String::as_str),
        Some("captured")
    );
    assert_eq!(
        derived
            .file_resolution_context()
            .env()
            .get("CLAUDINE_INVOCATION_CONTEXT_TEST")
            .map(String::as_str),
        Some("captured")
    );
    assert_eq!(
        derived.file_resolution_context().home_dir(),
        captured_home.as_deref()
    );
    drop(guard);
}

/// Point every home variable at one directory, restoring the prior state when
/// the returned guards drop.
fn set_home_variables(value: &Path) -> Vec<test_toolkit::EnvGuard> {
    HOME_VARIABLES
        .iter()
        .map(|name| test_toolkit::EnvGuard::set_safe(name, value))
        .collect()
}

/// The launch home is a snapshot, not a live read. Every variable the
/// invocation recorded must keep its launch value once the process moves on,
/// because child-environment assembly projects the baseline rather than the
/// wrapper's current process state.
#[test]
#[serial_test::serial(cwd, env)]
fn home_and_env_baselines_do_not_follow_a_post_capture_mutation() {
    let launch_home = TempDir::new().unwrap();
    let moved_home = TempDir::new().unwrap();
    let guards = set_home_variables(launch_home.path());

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), launch_home.path()).unwrap();
    let resolved_at_capture = invocation.home_dir().map(Path::to_path_buf);

    let moved = set_home_variables(moved_home.path());
    assert_eq!(
        std::env::var_os("HOME").as_deref(),
        Some(moved_home.path().as_os_str()),
        "the mutation this test relies on did not take effect"
    );

    for (name, value) in invocation.home_baseline().variables() {
        assert_eq!(
            value,
            Some(launch_home.path().as_os_str()),
            "{name} must keep its launch value after an ambient mutation"
        );
    }
    assert_eq!(
        invocation.env_baseline().get("HOME"),
        Some(launch_home.path().as_os_str())
    );
    // Downstream projections of the same snapshot must agree with it.
    assert_eq!(
        invocation.home_dir(),
        resolved_at_capture.as_deref(),
        "the resolved home moved with the ambient environment"
    );
    assert_eq!(
        invocation.environment().get("HOME").map(String::as_str),
        launch_home.path().to_str()
    );
    #[cfg(unix)]
    assert_eq!(invocation.home_dir(), Some(launch_home.path()));

    drop(moved);
    drop(guards);
}

/// `HOME` is absent on a native Windows launch and on a stripped Unix
/// environment. The baseline records that absence as absence: inventing a value
/// from a sibling variable would hand a provider a home the launch never had.
#[test]
#[serial_test::serial(cwd, env)]
fn an_absent_home_is_captured_as_absent_and_is_not_synthesized() {
    let profile_home = TempDir::new().unwrap();
    let home = test_toolkit::EnvGuard::remove_safe("HOME");
    let user_profile = test_toolkit::EnvGuard::set_safe("USERPROFILE", profile_home.path());

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), profile_home.path()).unwrap();

    assert_eq!(invocation.home_baseline().variable("HOME"), None);
    assert_eq!(
        invocation.home_baseline().variable("USERPROFILE"),
        Some(profile_home.path().as_os_str())
    );
    assert_eq!(invocation.env_baseline().get("HOME"), None);
    assert!(!invocation.environment().contains_key("HOME"));

    drop(user_profile);
    drop(home);
}

/// An empty `HOME` is a value a child can observe, and it is not the same
/// launch state as an unset one. Windows deletes a variable assigned an empty
/// string, so only Unix can express the distinction.
#[cfg(unix)]
#[test]
#[serial_test::serial(cwd, env)]
fn an_empty_home_is_captured_as_a_present_empty_value() {
    let fixture = TempDir::new().unwrap();
    let home = test_toolkit::EnvGuard::set_safe("HOME", "");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();

    assert_eq!(
        invocation.home_baseline().variable("HOME"),
        Some(std::ffi::OsStr::new(""))
    );
    assert_eq!(
        invocation.env_baseline().get("HOME"),
        Some(std::ffi::OsStr::new(""))
    );

    drop(home);
}

/// A Unix home need not be UTF-8. The raw baseline round-trips it byte for
/// byte, while the lossy `String` map cannot carry it at all — which is the
/// whole reason the raw record exists beside the map.
#[cfg(unix)]
#[test]
#[serial_test::serial(cwd, env)]
fn a_non_utf8_home_survives_the_raw_baseline_round_trip() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let fixture = TempDir::new().unwrap();
    let mut raw = fixture.path().as_os_str().as_bytes().to_vec();
    raw.extend_from_slice(&[0xff, 0xfe]);
    let value = std::ffi::OsString::from_vec(raw);
    let home = test_toolkit::EnvGuard::set_safe("HOME", &value);

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();

    assert_eq!(
        invocation.home_baseline().variable("HOME"),
        Some(value.as_os_str())
    );
    assert_eq!(
        invocation.env_baseline().get("HOME"),
        Some(value.as_os_str())
    );
    assert_eq!(
        invocation.environment().get("HOME"),
        None,
        "a non-UTF-8 value has no lossless String form and must not be guessed at"
    );

    drop(home);
}

#[test]
fn launch_and_same_repository_source_share_one_topology_probe() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let source = fixture.path().join("area/pkg/prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();

    assert_eq!(source_context.repository_root(), Some(fixture.path()));
    let expected_area = fixture.path().join("area");
    assert_eq!(source_context.package_area_root(), Some(expected_area.as_path()));
    let expected_package = fixture.path().join("area/pkg");
    assert_eq!(source_context.package_root(), Some(expected_package.as_path()));
    assert_eq!(
        source_context.file_resolution_context().package_area(),
        Some(expected_area.as_path())
    );
    assert_eq!(
        source_context.file_resolution_context().package_root(),
        Some(expected_package.as_path())
    );
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 1);
    assert_eq!(work.topology_probes, 1);
    assert!(work.topology_reuses >= 1);
}

#[test]
#[serial_test::serial(cwd)]
fn standalone_darkmatter_and_claudine_file_plans_have_scope_parity() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let package = fixture.path().join("area/pkg");
    let source = package.join("prompt.md");
    fs::write(&source, "prompt").unwrap();
    let original_cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&package).unwrap();

    let standalone = darkmatter::markdown::compose::build_resolution_context(
        &darkmatter::markdown::compose::RequestSnapshot::from_process().unwrap().at_request_dir(&package),
    )
    .unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &package).unwrap();
    let claudine = invocation.launch_file_resolution_context();

    let paths = |reference: &str, context: &FileResolutionContext| {
        biscuit_file::FileReference::new(reference)
            .unwrap()
            .candidate_plan(context)
            .unwrap()
            .into_iter()
            .map(|candidate| (candidate.path().to_path_buf(), candidate.provenance()))
            .collect::<Vec<_>>()
    };
    assert_eq!(paths("^shared.md", &standalone), paths("^shared.md", claudine));
    assert_eq!(paths("shared.md", &standalone), paths("shared.md", claudine));

    let standalone_intrinsic = paths("@shared.md", &standalone);
    let claudine_plan = paths("@shared.md", claudine);
    let claudine_intrinsic = claudine_plan
        .iter()
        .filter(|(_, provenance)| *provenance != biscuit_file::RootProvenance::Magic)
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(standalone_intrinsic, claudine_intrinsic);
    assert!(
        claudine_plan.iter().any(|(path, provenance)| {
            *provenance == biscuit_file::RootProvenance::Magic
                && path == &package.join("prompts/shared.md")
        }),
        "Claudine conventions must be prepended independently from intrinsic parity"
    );

    std::env::set_current_dir(original_cwd).unwrap();
}

#[test]
fn nested_sources_keep_launch_at_conventions_while_reanchoring_source_scopes() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    fs::create_dir_all(fixture.path().join("alpha/lib")).unwrap();
    fs::create_dir_all(fixture.path().join("beta/lib")).unwrap();
    fs::write(
        fixture.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"alpha/lib\", \"beta/lib\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    for (name, area) in [("alpha", "alpha"), ("beta", "beta")] {
        fs::write(
            fixture.path().join(format!("{area}/lib/Cargo.toml")),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )
        .unwrap();
    }
    let alpha = fixture.path().join("alpha/lib/alpha.md");
    let beta = fixture.path().join("beta/lib/beta.md");
    fs::write(&alpha, "alpha").unwrap();
    fs::write(&beta, "beta").unwrap();
    // Launched from alpha/lib: the launch `@` scope selects alpha's package.
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path().join("alpha/lib").as_path()).unwrap();

    let alpha_context = invocation.derive_source(&alpha).unwrap();
    let beta_context = invocation.derive_source(&beta).unwrap();

    // Ruling 2 of 2026-09-23-local-before-home: a nested `@x.md` keeps
    // searching the launch tree, so the prompt conventions of BOTH derived
    // contexts stay pinned to the launch package rather than re-anchoring on
    // each source's own package.
    for context in [
        alpha_context.file_resolution_context(),
        beta_context.file_resolution_context(),
    ] {
        let roots = context.prepended_magic_paths();
        assert!(
            roots.contains(&fixture.path().join("alpha/lib/prompts")),
            "launch conventions missing: {roots:?}"
        );
        assert!(
            !roots.contains(&fixture.path().join("beta/lib/prompts")),
            "source package must not re-anchor `@` conventions: {roots:?}"
        );
        assert_eq!(
            context.launch_scope().package_root(),
            Some(fixture.path().join("alpha/lib").as_path())
        );
    }

    // The source-relative anchors still follow each source: `&`, `^`, and
    // bare references from the beta prompt keep beta's own package scope.
    assert_eq!(
        alpha_context.file_resolution_context().package_root(),
        Some(fixture.path().join("alpha/lib").as_path())
    );
    assert_eq!(
        beta_context.file_resolution_context().package_root(),
        Some(fixture.path().join("beta/lib").as_path())
    );
}

#[test]
fn same_repository_serial_sources_stay_within_launch_work_bounds() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let first = fixture.path().join("area/pkg/first.md");
    let second = fixture.path().join("docs/second.md");
    fs::create_dir_all(second.parent().unwrap()).unwrap();
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let first_context = invocation.derive_source(&first).unwrap();
    let second_context = invocation.derive_source(&second).unwrap();

    assert_eq!(first_context.repository_root(), Some(fixture.path()));
    assert_eq!(second_context.repository_root(), Some(fixture.path()));
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 1);
    assert_eq!(work.topology_probes, 1);
    assert!(work.topology_reuses >= 2);
    assert_eq!(work.ambient_fallbacks, 0);
}

#[test]
fn same_repository_parallel_sources_stay_within_launch_work_bounds() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let first = fixture.path().join("area/pkg/first.md");
    let second = fixture.path().join("docs/second.md");
    fs::create_dir_all(second.parent().unwrap()).unwrap();
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    std::thread::scope(|scope| {
        let left = invocation.clone();
        let right = invocation.clone();
        scope.spawn(move || left.derive_source(&first).unwrap());
        scope.spawn(move || right.derive_source(&second).unwrap());
    });

    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 1);
    assert_eq!(work.topology_probes, 1);
    assert!(work.topology_reuses >= 2);
    assert_eq!(work.ambient_fallbacks, 0);
}

#[test]
fn prepared_context_consumer_accounting_is_concurrency_safe() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let consumers = [
        PreparedContextConsumer::Preflight,
        PreparedContextConsumer::Body,
        PreparedContextConsumer::EffectiveFrontmatter,
        PreparedContextConsumer::LoopCondition,
        PreparedContextConsumer::Lifecycle,
    ];

    std::thread::scope(|scope| {
        for _ in 0..8 {
            let invocation = invocation.clone();
            scope.spawn(move || {
                for consumer in consumers {
                    invocation.record_prepared_context_consumer(consumer);
                }
            });
        }
    });

    assert_eq!(
        invocation.work_snapshot().prepared_context_consumers,
        BTreeMap::from([
            ("body".to_string(), 8),
            ("effective-frontmatter".to_string(), 8),
            ("lifecycle".to_string(), 8),
            ("loop-condition".to_string(), 8),
            ("preflight".to_string(), 8),
        ])
    );
}

#[test]
fn document_epoch_tokens_isolate_overlapping_work() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let left = invocation.begin_document_epoch();
    let right = invocation.begin_document_epoch();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));

    std::thread::scope(|scope| {
        let left_barrier = std::sync::Arc::clone(&barrier);
        let left = left.clone();
        scope.spawn(move || {
            let requirements =
                darkmatter::markdown::compose::ContextRequirements::for_content("");
            let _context = left.capture_launch_context(&requirements);
            left.record_prepared_context_consumer(PreparedContextConsumer::Body);
            left_barrier.wait();
            left.record_prepared_context_consumer(PreparedContextConsumer::Lifecycle);
        });

        let right_barrier = std::sync::Arc::clone(&barrier);
        let right = right.clone();
        scope.spawn(move || {
            let requirements =
                darkmatter::markdown::compose::ContextRequirements::for_content("");
            let _context = right.capture_launch_context(&requirements);
            right.record_prepared_context_consumer(PreparedContextConsumer::Preflight);
            right_barrier.wait();
            right.record_prepared_context_consumer(
                PreparedContextConsumer::EffectiveFrontmatter,
            );
        });
    });

    assert_eq!(
        left.work_snapshot(),
        DocumentEpochWork {
            volatile_observations: Default::default(),
            launch_context_constructions: 1,
            launch_context_extensions: 0,
            ambient_fallbacks: 0,
            prepared_context_consumers: BTreeMap::from([
                ("body".to_string(), 1),
                ("lifecycle".to_string(), 1),
            ]),
        }
    );
    assert_eq!(
        right.work_snapshot(),
        DocumentEpochWork {
            volatile_observations: Default::default(),
            launch_context_constructions: 1,
            launch_context_extensions: 0,
            ambient_fallbacks: 0,
            prepared_context_consumers: BTreeMap::from([
                ("effective-frontmatter".to_string(), 1),
                ("preflight".to_string(), 1),
            ]),
        }
    );
}

#[test]
fn document_epoch_delta_keeps_exact_consumer_counts() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    invocation.record_prepared_context_consumer(PreparedContextConsumer::Preflight);
    let before = invocation.work_snapshot();

    invocation.record_prepared_context_consumer(PreparedContextConsumer::Body);
    invocation.record_prepared_context_consumer(PreparedContextConsumer::Body);
    invocation.record_prepared_context_consumer(PreparedContextConsumer::Lifecycle);
    invocation.record_ambient_fallback();

    assert_eq!(
        invocation.work_snapshot().document_epoch_since(&before),
        DocumentEpochWork {
            volatile_observations: Default::default(),
            launch_context_constructions: 0,
            launch_context_extensions: 0,
            ambient_fallbacks: 1,
            prepared_context_consumers: BTreeMap::from([
                ("body".to_string(), 2),
                ("lifecycle".to_string(), 1),
            ]),
        }
    );
}

#[test]
fn sibling_repository_serial_sources_add_one_repository_observation() {
    let fixture = TempDir::new().unwrap();
    let launch = fixture.path().join("launch");
    let sibling = fixture.path().join("sibling");
    fs::create_dir_all(&launch).unwrap();
    fs::create_dir_all(&sibling).unwrap();
    init_repo(&launch);
    init_repo(&sibling);
    write_workspace(&launch);
    write_workspace(&sibling);
    let first = sibling.join("area/pkg/first.md");
    let second = sibling.join("docs/second.md");
    fs::create_dir_all(second.parent().unwrap()).unwrap();
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch).unwrap();
    let first_context = invocation.derive_source(&first).unwrap();
    let second_context = invocation.derive_source(&second).unwrap();

    assert_eq!(first_context.repository_root(), Some(sibling.as_path()));
    assert_eq!(second_context.repository_root(), Some(sibling.as_path()));
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 2);
    assert_eq!(work.topology_probes, 2);
    assert!(work.topology_reuses >= 1);
    assert_eq!(work.ambient_fallbacks, 0);
}

#[test]
fn repeated_derivation_for_retry_resume_and_jit_reuses_invocation_evidence() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let source = fixture.path().join("area/pkg/prompt.md");
    fs::write(&source, "first revision").unwrap();
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_content("{{ ctx.repo_root }}");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    for revision in 0..6 {
        fs::write(&source, format!("revision {revision}")).unwrap();
        let source_context = invocation.derive_source(&source).unwrap();
        let evidence = invocation.runtime_evidence(&RunEvidence::default(), &source_context, &requirements);
        let context = darkmatter::markdown::compose::ComposeContext::capture_with_evidence(
            source_context.base_dir(),
            &requirements,
            &evidence,
        );
        assert_eq!(
            context.get("repo_root").and_then(serde_json::Value::as_str),
            Some(biscuit_file::to_forward_slash_string(fixture.path()).as_str())
        );
    }

    assert_eq!(fs::read_to_string(&source).unwrap(), "revision 5");
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 1);
    assert_eq!(work.topology_probes, 1);
    assert!(work.topology_reuses >= 6);
    assert_eq!(work.ambient_fallbacks, 0);
    // `repo` clones what the repository entry already holds, so no iteration
    // may be charged as capture work; all six are reuses.
    assert_eq!(work.runtime_evidence_captures.get("repo"), None);
    assert_eq!(work.runtime_evidence_reuses.get("repo"), Some(&6));
}

/// A volatile group whose evidence costs real work is observed once per run
/// no matter how many documents or derivations in that run ask for it, and is
/// counted as a volatile observation rather than a stable capture.
#[test]
fn repeated_requests_in_one_run_observe_volatile_evidence_once() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let first = fixture.path().join("area/pkg/first.md");
    let second = fixture.path().join("area/pkg/second.md");
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_content("{{ ctx.dirty_files }}");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let run = RunEvidence::default();
    let first_context = invocation.derive_source(&first).unwrap();
    let _ = invocation.runtime_evidence(&run, &first_context, &requirements);
    let _ = invocation.runtime_evidence(&run, &first_context, &requirements);
    let second_context = invocation.derive_source(&second).unwrap();
    let _ = invocation.runtime_evidence(&run, &second_context, &requirements);

    assert_eq!(first_context.base_dir(), second_context.base_dir());
    let work = invocation.work_snapshot();
    assert_eq!(work.volatile_observations.get("file_changes"), Some(&1));
    assert_eq!(work.runtime_evidence_captures.get("file_changes"), None);
    assert_eq!(work.runtime_evidence_reuses.get("file_changes"), Some(&2));
    // `datetime` holds no evidence at all and must never look like work.
    assert_eq!(work.runtime_evidence_captures.get("datetime"), None);
    assert_eq!(work.runtime_evidence_reuses.get("datetime"), Some(&3));
    assert_eq!(work.git_root_discoveries, 1);
}

/// The supplied-evidence OS request must stay the request Darkmatter's own
/// ambient capture issues, so that replacing ambient capture with request-owned
/// evidence changes neither the cost of `ctx.os*` nor its value.
#[test]
fn supplied_os_evidence_matches_ambient_os_capture() {
    let fixture = TempDir::new().unwrap();
    let content =
        "{{ ctx.os }} {{ ctx.os_distro }} {{ ctx.os_version }} {{ ctx.os_package_manager }}";
    let source = fixture.path().join("prompt.md");
    fs::write(&source, content).unwrap();
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(content);

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();
    let evidence = invocation.runtime_evidence(&RunEvidence::default(), &source_context, &requirements);
    let supplied = darkmatter::markdown::compose::ComposeContext::capture_with_evidence(
        source_context.base_dir(),
        &requirements,
        &evidence,
    );
    let ambient = darkmatter::markdown::compose::ComposeContext::capture_for_content(
        source_context.base_dir(),
        content,
    );

    let os_keys = |context: &darkmatter::markdown::compose::ComposeContext| {
        context
            .keys()
            .filter(|key| *key == "os" || key.starts_with("os_"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let supplied_keys = os_keys(&supplied);
    assert!(
        !supplied_keys.is_empty(),
        "supplied capture projected no `ctx.os*` key for a document that references them"
    );
    assert_eq!(
        supplied_keys,
        os_keys(&ambient),
        "supplied and ambient capture must project the same `ctx.os*` keys"
    );
    for key in supplied_keys {
        assert_eq!(
            supplied.get(&key),
            ambient.get(&key),
            "supplied and ambient capture must agree on `ctx.{key}`"
        );
    }
}

#[test]
fn non_repository_sources_cache_exact_absence_without_topology() {
    let fixture = TempDir::new().unwrap();
    let source = fixture.path().join("prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let first = invocation.derive_source(&source).unwrap();
    let second = invocation.derive_source(&source).unwrap();

    assert!(first.repository().is_absent());
    assert!(second.repository().is_absent());
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 1);
    assert_eq!(work.topology_probes, 0);
}

#[test]
fn nested_repository_gets_a_distinct_observation() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let nested = fixture.path().join("nested");
    fs::create_dir_all(&nested).unwrap();
    init_repo(&nested);
    fs::write(
        nested.join("Cargo.toml"),
        "[package]\nname = \"nested\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    let source = nested.join("prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();

    assert_eq!(source_context.repository_root(), Some(nested.as_path()));
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 2);
    assert_eq!(work.topology_probes, 2);
}

#[test]
fn linked_worktrees_keep_distinct_repository_keys() {
    let fixture = TempDir::new().unwrap();
    let main = fixture.path().join("main");
    let linked = fixture.path().join("linked");
    fs::create_dir_all(&main).unwrap();
    init_repo(&main);
    fs::write(main.join("tracked.txt"), "tracked").unwrap();
    let commit = Command::new("git")
        .args([
            "-c",
            "user.name=Claudine Test",
            "-c",
            "user.email=claudine@example.invalid",
            "add",
            "tracked.txt",
        ])
        .current_dir(&main)
        .status()
        .unwrap();
    assert!(commit.success());
    let commit = Command::new("git")
        .args([
            "-c",
            "user.name=Claudine Test",
            "-c",
            "user.email=claudine@example.invalid",
            "commit",
            "-q",
            "-m",
            "fixture",
        ])
        .current_dir(&main)
        .status()
        .unwrap();
    assert!(commit.success());
    let worktree = Command::new("git")
        .args(["worktree", "add", "-q", "-b", "linked", linked.to_str().unwrap()])
        .current_dir(&main)
        .status()
        .unwrap();
    assert!(worktree.success());
    let source = linked.join("prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &main).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();
    let launch_identity = invocation
        .launch_repository()
        .filesystem_observation()
        .repository_identity()
        .unwrap()
        .unwrap()
        .clone();
    let linked_identity = source_context
        .repository()
        .filesystem_observation()
        .repository_identity()
        .unwrap()
        .unwrap()
        .clone();

    assert_ne!(
        RepositoryKey::from_identity(&launch_identity),
        RepositoryKey::from_identity(&linked_identity)
    );
    assert_eq!(invocation.work_snapshot().git_root_discoveries, 2);
}

#[test]
fn retained_launch_failure_projects_without_retry() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    fs::write(fixture.path().join(".git/config"), "[core\n").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let first = invocation.launch_repository();
    let first_message = first.failure().expect("typed failure").to_string();
    assert!(first.diagnostic().is_some());
    let _ = invocation.launch_context();
    let _ = invocation.launch_workspace_context(None);
    let _ = invocation.environment_context();
    let second = invocation.launch_repository();

    assert_eq!(second.failure().unwrap().to_string(), first_message);
    assert!(second.diagnostic().is_some());
    let event = first.captured_diagnostic().unwrap().occurrence().unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "system/file/not-readable");
    assert_eq!(event.facts().detail()["operation"], "discover-repository");
    assert!(Arc::ptr_eq(&event, &second.captured_diagnostic().unwrap().occurrence().unwrap().finished()));
    assert_eq!(invocation.work_snapshot().git_root_discoveries, 1);

    let fallback = LaunchContext::from_cwd(fixture.path()).expect_err("invalid repository config also refuses the uncached launcher");
    let fallback = RestoredDiagnostic::capture(&fallback);
    let fallback = crate::diagnostics::user_events::selected(&fallback).unwrap().finished();
    assert_eq!(fallback.facts().classification, event.facts().classification);
    assert_eq!(fallback.facts().detail()["operation"], "discover-repository");
    assert!(fallback.facts().detail()["reason"].as_str().unwrap().contains("configuration"));
    assert!(!Arc::ptr_eq(&event, &fallback), "an independent observation has its own event");
}

#[test]
fn parallel_sources_in_one_unseen_repository_are_single_flight() {
    let fixture = TempDir::new().unwrap();
    let launch = fixture.path().join("launch");
    let repository = fixture.path().join("sibling");
    fs::create_dir_all(&launch).unwrap();
    fs::create_dir_all(repository.join("docs")).unwrap();
    init_repo(&repository);
    write_workspace(&repository);
    let first = repository.join("area/pkg/first.md");
    let second = repository.join("docs/second.md");
    fs::write(&first, "first").unwrap();
    fs::write(&second, "second").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch).unwrap();
    std::thread::scope(|scope| {
        let left = invocation.clone();
        let right = invocation.clone();
        scope.spawn(move || left.derive_source(&first).unwrap());
        scope.spawn(move || right.derive_source(&second).unwrap());
    });

    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 2);
    assert_eq!(work.topology_probes, 1);
    assert!(work.topology_reuses >= 1);
}

/// A launch reached through a symlinked ancestor must not re-discover Git for
/// sources inside it, and must keep projecting the authored root it was given.
///
/// Unix-gated: creating a directory symlink on Windows needs Developer Mode or
/// elevation, so the guarantee is pinned on the platforms that can express it.
#[test]
#[cfg(unix)]
fn symlinked_launch_ancestor_reuses_one_observation_and_authored_root() {
    let fixture = TempDir::new().unwrap();
    let real = fixture.path().join("real");
    fs::create_dir_all(&real).unwrap();
    init_repo(&real);
    write_workspace(&real);
    let aliased = fixture.path().join("aliased");
    std::os::unix::fs::symlink(&real, &aliased).unwrap();
    let source = aliased.join("area/pkg/prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &aliased).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();

    assert_eq!(source_context.repository_root(), Some(aliased.as_path()));
    assert_eq!(
        invocation.launch_repository().repo_root(),
        Some(aliased.as_path())
    );
    assert_eq!(
        source_context.package_area_root(),
        Some(aliased.join("area").as_path())
    );
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, 1);
    assert_eq!(work.topology_probes, 1);
    assert!(work.topology_reuses >= 1);
}

/// A repository nested under a symlinked launch still earns its own entry.
#[test]
#[cfg(unix)]
fn symlinked_launch_ancestor_still_separates_nested_repositories() {
    let fixture = TempDir::new().unwrap();
    let real = fixture.path().join("real");
    fs::create_dir_all(&real).unwrap();
    init_repo(&real);
    write_workspace(&real);
    let nested = real.join("nested");
    fs::create_dir_all(&nested).unwrap();
    init_repo(&nested);
    let aliased = fixture.path().join("aliased");
    std::os::unix::fs::symlink(&real, &aliased).unwrap();
    let source = aliased.join("nested/prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &aliased).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();

    assert_eq!(
        source_context.repository_root(),
        Some(aliased.join("nested").as_path())
    );
    assert_eq!(invocation.work_snapshot().git_root_discoveries, 2);
}

#[test]
fn path_containment_is_component_bounded() {
    let root = Path::new("/repo");
    assert!(Path::new("/repo/docs").starts_with(root));
    assert!(!Path::new("/repository/docs").starts_with(root));
}

#[test]
fn repository_keys_preserve_windows_drive_and_unc_shapes() {
    let drive = RepositoryKey {
        worktree_root: PathBuf::from(r"C:\Work\repo"),
        git_dir: PathBuf::from(r"C:\Work\repo\.git"),
    };
    let drive_prefix_collision = RepositoryKey {
        worktree_root: PathBuf::from(r"C:\Work\repository"),
        git_dir: PathBuf::from(r"C:\Work\repository\.git"),
    };
    let unc = RepositoryKey {
        worktree_root: PathBuf::from(r"\\server\share\repo"),
        git_dir: PathBuf::from(r"\\server\share\repo\.git"),
    };

    assert_ne!(drive, drive_prefix_collision);
    assert_ne!(drive, unc);
}

// --- Launch-anchored prepared-context capture (ctx-launch-anchor) ----------

fn repo_area_requirements() -> darkmatter::markdown::compose::ContextRequirements {
    darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.area }} {{ ctx.repo_root }}",
    )
}

#[test]
fn repository_only_context_retains_git_identity() {
    use darkmatter::markdown::compose::{ContextGroup, ContextRequirements};

    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    assert!(Command::new("git")
        .args(["remote", "add", "origin", "https://example.com/team/fixture-repo.git"])
        .current_dir(fixture.path())
        .status()
        .unwrap()
        .success());
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let before = invocation.work_snapshot();
    let requirements = ContextRequirements::for_content(
        "git commits in the **{{ctx.repo}}** repo has completed; area={{ctx.area}}",
    );
    assert!(!requirements.contains(ContextGroup::Git));

    let context = invocation.capture_launch_context(&requirements);
    assert_eq!(context.get("repo"), Some(&serde_json::json!("fixture-repo")));
    assert_eq!(context.get("area"), Some(&serde_json::json!("")));
    assert!(context.diagnostics().is_empty(), "{:?}", context.diagnostics());
    let after = invocation.work_snapshot();
    assert_eq!(after.git_root_discoveries, before.git_root_discoveries);
    assert_eq!(after.topology_probes, before.topology_probes);
}

#[test]
fn repository_dependent_groups_receive_complete_evidence() {
    use darkmatter::markdown::compose::{ContextGroup, ContextRequirements};

    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    for content in ["{{ctx.staged_files}}", "{{ctx.programming_language}}", "{{ctx.docs_readme}}"] {
        let requirements = ContextRequirements::for_content(content);
        assert!(!requirements.contains(ContextGroup::Git));
        assert!(!requirements.contains(ContextGroup::Repo));
        assert!(requirements.iter().any(|group| matches!(
            group, ContextGroup::FileChanges | ContextGroup::Languages | ContextGroup::Documents
        )));
        let context = invocation.capture_launch_context(&requirements);
        assert!(context.diagnostics().is_empty(), "{content}: {:?}", context.diagnostics());
    }
}

/// AC2: a document stored in one package area, launched from another, reports
/// the launch area through the launch-capture seam.
#[test]
fn launch_capture_reports_the_launch_area_not_the_source_area() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let opposing = fixture.path().join("other/pkg");
    fs::create_dir_all(&opposing).unwrap();
    fs::write(
        fixture.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"area/pkg\", \"other/pkg\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    fs::write(
        opposing.join("Cargo.toml"),
        "[package]\nname = \"opposing\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    let launch_dir = fixture.path().join("area/pkg");
    let source = opposing.join("prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch_dir).unwrap();
    let context = invocation.capture_launch_context(&repo_area_requirements());

    assert_eq!(
        context.get("area").and_then(serde_json::Value::as_str),
        Some("fixture"),
        "the launch area's own package must win over the source's area"
    );
    assert_eq!(
        context.get("repo_root").and_then(serde_json::Value::as_str),
        Some(biscuit_file::to_forward_slash_string(fixture.path()).as_str())
    );
    let work = invocation.work_snapshot();
    assert_eq!(work.launch_context_constructions, 1);
    assert_eq!(work.launch_context_extensions, 0);
    assert_eq!(work.ambient_fallbacks, 0);
}

/// AC2, repository split: a source stored in another repository must not
/// substitute that repository for the launch repository.
#[test]
fn launch_capture_keeps_the_launch_repository_for_external_sources() {
    let fixture = TempDir::new().unwrap();
    let launch_repo = fixture.path().join("launch");
    let external_repo = fixture.path().join("external");
    fs::create_dir_all(&launch_repo).unwrap();
    fs::create_dir_all(&external_repo).unwrap();
    init_repo(&launch_repo);
    init_repo(&external_repo);
    write_workspace(&launch_repo);
    let source = external_repo.join("prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch_repo).unwrap();
    let context = invocation.capture_launch_context(&repo_area_requirements());

    assert_eq!(
        context.get("repo_root").and_then(serde_json::Value::as_str),
        Some(biscuit_file::to_forward_slash_string(&launch_repo).as_str()),
        "an external source repository must not become the launch repository"
    );
}

/// AC3, inverse: launching outside every repository reports no repository
/// facts even when a derived source lives inside one.
#[test]
fn launch_capture_outside_any_repository_reports_no_repository_facts() {
    let fixture = TempDir::new().unwrap();
    let outside = fixture.path().join("outside");
    let repo = fixture.path().join("repo");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(&repo).unwrap();
    init_repo(&repo);
    write_workspace(&repo);
    let source = repo.join("area/pkg/prompt.md");
    fs::write(&source, "prompt").unwrap();

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &outside).unwrap();
    let source_context = invocation.derive_source(&source).unwrap();
    assert_eq!(
        source_context.repository_root(),
        Some(repo.as_path()),
        "fixture check: the source itself is inside a repository"
    );
    let context = invocation.capture_launch_context(&repo_area_requirements());

    assert_eq!(
        context.get("repo_root"),
        Some(&serde_json::Value::Null),
        "prompt location must not fill missing launch facts"
    );
    assert_eq!(
        context.get("area").and_then(serde_json::Value::as_str),
        Some(""),
        "no launch repository means no launch package area"
    );
}

/// AC11: repeated launch projections reuse retained evidence — no extra Git
/// discovery or topology probe after invocation capture.
#[test]
fn repeated_launch_projections_reuse_retained_evidence() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    // A second member: a single-package workspace is not classified as a
    // monorepo, and `ctx.area` needs one to report the launch package.
    fs::create_dir_all(fixture.path().join("sibling")).unwrap();
    fs::write(
        fixture.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"area/pkg\", \"sibling\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    fs::write(
        fixture.path().join("sibling/Cargo.toml"),
        "[package]\nname = \"sibling\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    let launch_dir = fixture.path().join("area/pkg");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch_dir).unwrap();
    let baseline = invocation.work_snapshot();
    for _ in 0..4 {
        let context = invocation.capture_launch_context(&repo_area_requirements());
        assert_eq!(
            context.get("area").and_then(serde_json::Value::as_str),
            Some("fixture")
        );
    }
    let after = invocation.work_snapshot();
    assert_eq!(after.git_root_discoveries, baseline.git_root_discoveries);
    assert_eq!(after.topology_probes, baseline.topology_probes);
    assert_eq!(after.launch_context_constructions, 4);
    assert_eq!(after.launch_context_extensions, 0);
    assert_eq!(after.ambient_fallbacks, 0);
    // `repo` clones retained evidence; every projection is a reuse.
    assert_eq!(after.runtime_evidence_captures.get("repo"), None);
    assert_eq!(after.runtime_evidence_reuses.get("repo"), Some(&4));
}

/// D4/AC5: same-epoch extension projects only the missing groups and never
/// re-anchors; the anchor, environment, and captured values are preserved.
#[test]
fn launch_extension_projects_missing_groups_without_reanchoring() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    let launch_dir = fixture.path().join("area/pkg");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch_dir).unwrap();
    let base_requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.repo_root }}",
    );
    let mut context = invocation.capture_launch_context(&base_requirements);
    assert!(
        !context
            .capture_requirements()
            .contains(darkmatter::markdown::compose::ContextGroup::FileChanges)
    );
    let anchor = context.anchor().to_path_buf();
    let repo_root = context.get("repo_root").cloned();

    let grown = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.repo_root }} {{ ctx.dirty_files }}",
    );
    invocation.extend_launch_context(&mut context, &grown);

    assert!(
        context
            .capture_requirements()
            .contains(darkmatter::markdown::compose::ContextGroup::FileChanges)
    );
    assert!(context.get("dirty_files").is_some());
    assert_eq!(context.anchor(), anchor, "extension must not re-anchor");
    assert_eq!(context.get("repo_root"), repo_root.as_ref());
    let work = invocation.work_snapshot();
    assert_eq!(work.launch_context_constructions, 1);
    assert_eq!(work.launch_context_extensions, 1);

    // A requirements set the snapshot already satisfies records no extension.
    invocation.extend_launch_context(&mut context, &grown);
    assert_eq!(invocation.work_snapshot().launch_context_extensions, 1);
}

/// Commit `message` in `root` with a fixture identity.
fn commit_all(root: &Path, message: &str) {
    for args in [
        vec!["add", "-A"],
        vec!["commit", "-q", "--allow-empty", "-m", message],
    ] {
        let status = Command::new("git")
            .args([
                "-c",
                "user.name=Claudine Test",
                "-c",
                "user.email=claudine@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(&args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} in {}", root.display());
    }
}

fn observed(refresh: CurrentRefresh) -> serde_json::Value {
    match refresh {
        CurrentRefresh::Observed(value) => value,
        CurrentRefresh::Unsupported => {
            panic!("the invocation should hold this capability")
        }
    }
}

/// `current.branch` observes the branch as it stands, not as launch froze it.
///
/// This is the whole point of the lazy root for Claudine: a wrapped agent that
/// switches branches mid-run must be reported on the branch it is actually on
/// when a lifecycle event asks.
#[test]
fn current_branch_observes_a_branch_switched_after_launch() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    commit_all(fixture.path(), "fixture");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let provider = invocation.current_provider();

    assert_eq!(observed(provider.refresh("branch")), serde_json::json!("main"));

    let status = Command::new("git")
        .args(["checkout", "-q", "-b", "feat/moved"])
        .current_dir(fixture.path())
        .status()
        .unwrap();
    assert!(status.success());

    assert_eq!(
        observed(provider.refresh("branch")),
        serde_json::json!("feat/moved"),
        "the refresh reads the retained repository handle again, rather than \
         replaying the launch observation"
    );
}

/// Refreshing never re-enters repository discovery.
///
/// Decision D3 fixes the launch anchor, the repository root, and package
/// topology for the whole request; only the facts layered over them refresh.
/// A discovery here would be the ambient rediscovery the launch anchor exists
/// to prevent, and it would silently follow a moved process CWD.
#[test]
fn refreshing_current_performs_no_repository_discovery() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    write_workspace(fixture.path());
    commit_all(fixture.path(), "fixture");

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let provider = invocation.current_provider();
    let before = invocation.work_snapshot();

    for key in ["branch", "dirty_files", "today", "area"] {
        let _ = provider.refresh(key);
    }

    assert_eq!(
        invocation.work_snapshot().git_root_discoveries,
        before.git_root_discoveries,
        "a refresh re-observes through the retained handle; it never discovers"
    );
}

/// An **observed absence** and an **unheld capability** are different answers.
///
/// `Observed(Null)` says the invocation looked and there is nothing there —
/// the same thing eager `ctx.branch` reports outside a repository.
/// `Unsupported` says it cannot look at all, which Darkmatter turns into
/// `null` plus a `PartialRuntimeCapture` diagnostic. Collapsing the two would
/// make a genuine capability gap indistinguishable from a real empty value.
#[test]
fn an_observed_absence_is_not_the_same_answer_as_an_unheld_capability() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let provider = invocation.current_provider();

    assert_eq!(
        provider.refresh("not_a_context_variable"),
        CurrentRefresh::Unsupported,
        "an uncataloged name names no group and can never be observed"
    );
    assert_eq!(
        provider.refresh("branch"),
        CurrentRefresh::Observed(serde_json::Value::Null),
        "a non-repository launch observed that there is no branch"
    );
}

/// `current.claudine_pid` is the running wrapper, never the launch
/// environment's `CLAUDINE_PID`, which a caller can set to anything.
#[test]
fn the_wrapper_pid_is_the_running_process_whatever_the_environment_says() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let spoofed = invocation.enter_document(DocumentEnvironment::new(
        [("CLAUDINE_PID".to_string(), "424242".to_string())].into_iter().collect(),
    ));
    for provider in [invocation.current_provider(), spoofed.current_provider()] {
        assert_eq!(observed(provider.refresh("claudine_pid")), serde_json::json!(std::process::id()));
    }
    assert_eq!(
        observed(claudine_current_provider(None, None).refresh("claudine_pid")),
        serde_json::json!(std::process::id()),
        "a preparation with no invocation still knows its own process"
    );
}

/// The child is the attempt cell's: an observed `null` until a spawn records
/// one (never an unsupported read), and only that attempt's cell answers.
#[test]
fn the_agent_pid_is_the_attempts_own_cell_and_an_observed_null_without_one() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let attempt = AttemptPid::default();
    let other = AttemptPid::default();
    let provider = claudine_current_provider(Some(&invocation), Some(&attempt));

    assert_eq!(provider.refresh("agent_pid"), CurrentRefresh::Observed(serde_json::Value::Null));
    attempt.set(Some(4242));
    other.set(Some(9999));
    assert_eq!(observed(provider.refresh("agent_pid")), serde_json::json!(4242));
    assert_eq!(
        invocation.current_provider().refresh("agent_pid"),
        CurrentRefresh::Observed(serde_json::Value::Null),
        "a scope with no attempt owns no child"
    );
    assert_eq!(
        claudine_current_provider(None, None).refresh("agent_pid"),
        CurrentRefresh::Observed(serde_json::Value::Null)
    );
    attempt.set(None);
    assert_eq!(attempt.get(), None);
}

/// Adding Claudine's members leaves every other key where it was: built-in
/// keys still refresh through the invocation, an uncataloged name is still
/// unsupported, and without an invocation a built-in key is unsupported.
#[test]
fn claudines_members_leave_unrelated_refreshes_unchanged() {
    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let attempt = AttemptPid::default();
    let provider = claudine_current_provider(Some(&invocation), Some(&attempt));
    assert_eq!(provider.refresh("branch"), invocation.current_provider().refresh("branch"));
    assert_eq!(provider.refresh("not_a_context_variable"), CurrentRefresh::Unsupported);
    assert_eq!(claudine_current_provider(None, Some(&attempt)).refresh("branch"), CurrentRefresh::Unsupported);
}

/// Counts the keys Claudine's provider is asked for, then answers as it.
#[derive(Debug)]
struct CountingProvider {
    inner: Arc<dyn CurrentProvider>,
    asked: Mutex<Vec<String>>,
}

impl CurrentProvider for CountingProvider {
    fn refresh(&self, key: &str) -> CurrentRefresh {
        self.asked.lock().unwrap().push(key.to_string());
        self.inner.refresh(key)
    }
}

/// Bare `current`, composed with the catalog and provider a Claudine
/// preparation installs, names the PID members without asking the provider
/// for anything; a member read through the same options does ask (the
/// control that the counter sees the provider).
#[test]
fn bare_current_composes_without_asking_claudines_provider() {
    use darkmatter::markdown::Markdown;
    use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest};

    let fixture = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let attempt = AttemptPid::default();
    attempt.set(Some(4242));
    let provider = Arc::new(CountingProvider {
        inner: claudine_current_provider(Some(&invocation), Some(&attempt)),
        asked: Mutex::new(Vec::new()),
    });
    let compose = |body: &str| {
        let options = ComposeOptions::new()
            .with_current_provider(provider.clone())
            .with_global_catalog(crate::composition::schema::globals::claudine_globals().into());
        let request = ComposeRequest::with_context(options, crate::test_support::context()).unwrap();
        let (composed, report) = Markdown::from(body).compose_with(&request).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        composed.content().trim().to_string()
    };

    let keys: Vec<String> = serde_json::from_str(&compose("{{ keys(current) }}\n")).unwrap();
    assert_eq!(keys[keys.len() - 2..], ["claudine_pid", "agent_pid"]);
    assert!(provider.asked.lock().unwrap().is_empty(), "{:?}", provider.asked);

    assert_eq!(compose("{{ current.agent_pid }}\n"), "4242");
    assert_eq!(*provider.asked.lock().unwrap(), ["agent_pid"]);
}

/// The PID members answer from the process and the attempt cell, never
/// through the invocation's launch repository: with that repository
/// unreadable after launch, a built-in key the invocation refreshes has no
/// answer, while both PIDs still do and no invocation work is recorded.
#[test]
fn the_pid_members_answer_without_the_launch_repository() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    commit_all(fixture.path(), "fixture");
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let attempt = AttemptPid::default();
    attempt.set(Some(4242));
    let provider = claudine_current_provider(Some(&invocation), Some(&attempt));
    assert_eq!(observed(provider.refresh("branch")), serde_json::json!("main"), "the control reads the repository");

    fs::write(fixture.path().join(".git/HEAD"), "not a reference\n").unwrap();
    assert_eq!(provider.refresh("branch"), CurrentRefresh::Unsupported, "the launch repository is now unreadable");
    let before = invocation.work_snapshot();

    assert_eq!(observed(provider.refresh("claudine_pid")), serde_json::json!(std::process::id()));
    assert_eq!(observed(provider.refresh("agent_pid")), serde_json::json!(4242));
    assert_eq!(invocation.work_snapshot(), before, "a PID read records no invocation work");
}

/// The five scope positions project the same way through supplied evidence as
/// they are specified to (R24–R26): `""` for a miss, never a sentinel and
/// never `null`.
///
/// The fifth position is the trap: a package area actually **named** `root` is
/// an ordinary area, and must not be confused with the repository root whose
/// area is the empty string.
#[test]
fn every_scope_position_projects_through_supplied_launch_evidence() {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    fs::create_dir_all(fixture.path().join("area/pkg")).unwrap();
    fs::create_dir_all(fixture.path().join("root/rooted")).unwrap();
    fs::write(
        fixture.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"area/pkg\", \"root/rooted\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    fs::write(
        fixture.path().join("area/pkg/Cargo.toml"),
        "[package]\nname = \"pkg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(
        fixture.path().join("root/rooted/Cargo.toml"),
        "[package]\nname = \"rooted\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    commit_all(fixture.path(), "fixture");

    let scope_at = |dir: &Path| {
        let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), dir).unwrap();
        let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
            "{{ ctx.area }} {{ ctx.current_package }} {{ ctx.current_package_area }}",
        );
        let context = invocation.capture_launch_context(&requirements);
        let read = |key: &str| {
            context
                .values()
                .get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| panic!("`ctx.{key}` must be a string, never null"))
                .to_string()
        };
        (
            read("area"),
            read("current_package"),
            read("current_package_area"),
        )
    };

    let outside = TempDir::new().unwrap();

    assert_eq!(
        scope_at(&fixture.path().join("area/pkg")),
        ("pkg".into(), "pkg".into(), "area".into()),
        "inside a package: the area is the package itself"
    );
    assert_eq!(
        scope_at(&fixture.path().join("area")),
        ("area".into(), String::new(), "area".into()),
        "inside an area but no package: no current package"
    );
    assert_eq!(
        scope_at(fixture.path()),
        (String::new(), String::new(), String::new()),
        "at the repository root every scope value is the empty string"
    );
    assert_eq!(
        scope_at(outside.path()),
        (String::new(), String::new(), String::new()),
        "outside a repository every scope value is the empty string"
    );
    assert_eq!(
        scope_at(&fixture.path().join("root/rooted")),
        ("rooted".into(), "rooted".into(), "root".into()),
        "an area literally named `root` is an ordinary area, not the \
         repository root"
    );
}

/// Run `git` in `root` with a fixture identity and no signing, so a host's
/// global configuration cannot change or block the fixture's history.
fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .expect("run git in the fixture");
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// A repository with one committed file that is modified but not staged.
fn repo_with_unstaged_change() -> TempDir {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    fs::write(fixture.path().join("tracked.txt"), "one\n").unwrap();
    git(fixture.path(), &["add", "tracked.txt"]);
    git(fixture.path(), &["commit", "-q", "-m", "initial"]);
    fs::write(fixture.path().join("tracked.txt"), "two\n").unwrap();
    fixture
}

fn staged_count(context: &darkmatter::markdown::compose::ComposeContext) -> usize {
    context
        .get("staged_files")
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len)
}

fn text<'a>(context: &'a darkmatter::markdown::compose::ComposeContext, key: &str) -> &'a str {
    context.get(key).and_then(serde_json::Value::as_str).unwrap_or_default()
}

/// Volatile Git state is observed once per run: a later run sees a change
/// made after an earlier run observed it, the earlier run keeps its own
/// observation, and stable identity is neither rediscovered nor changed.
#[test]
fn each_run_observes_volatile_evidence_once_and_keeps_stable_evidence() {
    let fixture = repo_with_unstaged_change();
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.staged_files }} {{ ctx.repo_root }} {{ ctx.cwd }}",
    );
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let before = invocation.work_snapshot();

    let first = invocation.begin_document_epoch();
    let first_context = first.capture_launch_context(&requirements);
    git(fixture.path(), &["add", "tracked.txt"]);
    let mut first_again = first_context.clone();
    let _ = first.extend_launch_context(
        &mut first_again,
        &darkmatter::markdown::compose::ContextRequirements::for_content("{{ ctx.dirty_files }}"),
    );
    let second = invocation.begin_document_epoch();
    let second_context = second.capture_launch_context(&requirements);

    assert_eq!(staged_count(&first_context), 0, "run A observed before staging");
    assert_eq!(staged_count(&first_again), 0, "same-run extension is not a refresh");
    assert_eq!(staged_count(&second_context), 1, "run B observes the staged file");
    for key in ["repo_root", "cwd"] {
        assert_eq!(text(&first_context, key), text(&second_context, key), "`{key}`");
    }
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, before.git_root_discoveries);
    assert_eq!(work.topology_probes, before.topology_probes);
    assert_eq!(work.volatile_observations.get("file_changes"), Some(&2));
    for epoch in [&first, &second] {
        assert_eq!(
            epoch.work_snapshot().volatile_observations.get("file_changes"),
            Some(&1),
            "each run observes the group once"
        );
    }
}

/// Which run first mentions a property has no effect on what a later run
/// observes: the later run's value is the same whether or not an earlier run
/// asked for the property before the change.
#[test]
fn first_mention_does_not_decide_a_later_runs_value() {
    let staged = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.staged_files }}",
    );
    let unrelated =
        darkmatter::markdown::compose::ContextRequirements::for_content("{{ ctx.repo_root }}");

    let observed_later = |earlier: &darkmatter::markdown::compose::ContextRequirements| {
        let fixture = repo_with_unstaged_change();
        let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
        let _ = invocation.begin_document_epoch().capture_launch_context(earlier);
        git(fixture.path(), &["add", "tracked.txt"]);
        staged_count(&invocation.begin_document_epoch().capture_launch_context(&staged))
    };

    assert_eq!(observed_later(&staged), 1, "the earlier run mentioned the property");
    assert_eq!(observed_later(&unrelated), 1, "the earlier run did not mention it");
}

/// A branch created between runs is the later run's `ctx.branch`; the earlier
/// run keeps the branch it observed.
#[test]
fn a_branch_change_between_runs_is_observed_by_the_later_run() {
    let fixture = repo_with_unstaged_change();
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_content("{{ ctx.branch }}");
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();

    let first = invocation.begin_document_epoch();
    let first_context = first.capture_launch_context(&requirements);
    git(fixture.path(), &["checkout", "-q", "-b", "feature"]);
    let mut extended = first_context.clone();
    let _ = first.extend_launch_context(&mut extended, &requirements);
    let later = invocation.begin_document_epoch().capture_launch_context(&requirements);

    assert_eq!(text(&first_context, "branch"), "main");
    assert_eq!(text(&extended, "branch"), "main");
    assert_eq!(text(&later, "branch"), "feature");
    assert_eq!(invocation.work_snapshot().volatile_observations.get("git"), Some(&2));
}

/// Epochs that join one run share its observation: a parallel group's
/// siblings begin from the capture taken before any of them started, and none
/// of them observes the working tree again.
#[test]
fn epochs_joining_one_run_share_its_observation() {
    let fixture = repo_with_unstaged_change();
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.staged_files }} {{ ctx.branch }}",
    );
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let group = RunEvidence::default();

    // The group's own capture, taken before any sibling starts.
    let _ = invocation.begin_document_epoch_in(&group).capture_launch_context(&requirements);
    git(fixture.path(), &["add", "tracked.txt"]);
    let siblings = [
        invocation.begin_document_epoch_in(&group),
        invocation.begin_document_epoch_in(&group),
    ];

    for sibling in &siblings {
        assert_eq!(staged_count(&sibling.capture_launch_context(&requirements)), 0);
        assert!(sibling.work_snapshot().volatile_observations.is_empty());
    }
    let work = invocation.work_snapshot();
    assert_eq!(work.volatile_observations.get("file_changes"), Some(&1));
    assert_eq!(work.volatile_observations.get("git"), Some(&1));
    let reentered = invocation.begin_document_epoch().capture_launch_context(&requirements);
    assert_eq!(staged_count(&reentered), 1, "a re-entering sibling starts a new run");
}

/// "Only what is found on the page" still holds per run: a run that names no
/// Git fact observes no Git state, however many runs there are.
#[test]
fn runs_that_name_no_git_fact_observe_no_git_state() {
    let fixture = repo_with_unstaged_change();
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.repo_root }} {{ ctx.repo }} {{ ctx.cwd }}",
    );
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();

    for _ in 0..3 {
        let _ = invocation.begin_document_epoch().capture_launch_context(&requirements);
    }

    assert!(invocation.work_snapshot().volatile_observations.is_empty());
}

/// Each new run builds exactly one prepared context and observes its volatile
/// Git state once, while identity, topology, and host discovery happen once
/// for the whole invocation however many runs ask for them.
#[test]
fn each_run_constructs_one_context_and_rediscovers_no_stable_evidence() {
    let fixture = repo_with_unstaged_change();
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.os }} {{ ctx.cpu_cores }} {{ ctx.staged_files }} {{ ctx.repo_root }}",
    );
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let before = invocation.work_snapshot();

    let runs: Vec<_> = (0..3)
        .map(|_| {
            let epoch = invocation.begin_document_epoch();
            let _ = epoch.capture_launch_context(&requirements);
            epoch
        })
        .collect();

    for (index, epoch) in runs.iter().enumerate() {
        let work = epoch.work_snapshot();
        assert_eq!(work.launch_context_constructions, 1, "run {index}");
        assert_eq!(work.launch_context_extensions, 0, "run {index}");
        assert_eq!(work.volatile_observations.get("file_changes"), Some(&1), "run {index}");
    }
    let work = invocation.work_snapshot();
    assert_eq!(work.git_root_discoveries, before.git_root_discoveries);
    assert_eq!(work.topology_probes, before.topology_probes);
    assert_eq!(work.launch_context_constructions, before.launch_context_constructions + 3);
    assert_eq!(work.volatile_observations.get("file_changes"), Some(&3));
    for group in ["os", "hardware"] {
        assert_eq!(work.runtime_evidence_captures.get(group), Some(&1), "`{group}`");
        assert_eq!(work.runtime_evidence_reuses.get(group), Some(&2), "`{group}`");
        assert!(!work.volatile_observations.contains_key(group), "`{group}` is stable");
    }
}

/// Siblings that join one run share its repository observation but not a
/// target identity: each layers its own `AGENT`/`MODEL` over the shared
/// capture, and `ctx.agent`/`ctx.model` follow that sibling's layer alone.
#[test]
fn siblings_sharing_one_run_keep_their_own_target_identity() {
    let fixture = repo_with_unstaged_change();
    let requirements = darkmatter::markdown::compose::ContextRequirements::for_content(
        "{{ ctx.staged_files }} {{ ctx.agent }} {{ ctx.model }}",
    );
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();
    let group = RunEvidence::default();
    let _ = invocation.begin_document_epoch_in(&group).capture_launch_context(&requirements);
    git(fixture.path(), &["add", "tracked.txt"]);

    let siblings = [("claude", "sonnet"), ("codex", "gpt-5")].map(|(agent, model)| {
        let mut context =
            invocation.begin_document_epoch_in(&group).capture_launch_context(&requirements);
        context.env_mut().insert("AGENT".to_string(), agent.to_string());
        context.env_mut().insert("MODEL".to_string(), model.to_string());
        (agent, model, context)
    });

    for (agent, model, context) in &siblings {
        assert_eq!(staged_count(context), 0, "`{agent}` reads the group's capture");
        let values = context.as_object();
        assert_eq!(values.get("agent").and_then(serde_json::Value::as_str), Some(*agent));
        assert_eq!(values.get("model").and_then(serde_json::Value::as_str), Some(*model));
    }
    assert_eq!(invocation.work_snapshot().volatile_observations.get("file_changes"), Some(&1));
}

/// A prompt opened as `~/.claudine/prompts/x.md` outside any repository takes
/// home as its tree root: its relative references may move around home but
/// not leave it. Derived from the path alone, the same prompt has only a
/// fallback root, which is what makes the anchor load-bearing.
#[test]
#[serial_test::serial(cwd, env)]
fn an_external_prompt_opened_through_home_takes_home_as_its_tree_root() {
    let home = TempDir::new().unwrap();
    let launch = TempDir::new().unwrap();
    let guards = set_home_variables(home.path());
    let prompts = home.path().join(".claudine/prompts");
    fs::create_dir_all(&prompts).unwrap();
    fs::write(prompts.join("x.md"), "prompt\n").unwrap();
    fs::write(home.path().join("shared.md"), "shared\n").unwrap();
    fs::write(launch.path().join("outside.md"), "outside\n").unwrap();
    // The two temp directories are siblings, so this leaves home.
    let escaping = format!(
        "../../../{}/outside.md",
        launch.path().file_name().unwrap().to_string_lossy()
    );

    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), launch.path()).unwrap();
    let source = crate::composition::resolve_composition_source_in_context(
        "~/.claudine/prompts/x.md",
        invocation.launch_file_resolution_context(),
    )
    .unwrap();
    let resolve = |context: &FileResolutionContext, raw: &str| {
        biscuit_file::FileReference::new(raw)
            .unwrap()
            .resolve_in_context(context)
    };

    let anchored = invocation.derive_composition_source(&source).unwrap();
    let context = anchored.file_resolution_context();
    let home_dir = invocation.home_dir().unwrap().to_path_buf();
    assert_eq!(context.base_dir(), home_dir);
    assert_eq!(context.base_dir_origin(), &biscuit_file::BaseDirOrigin::Home);
    assert_eq!(
        resolve(context, "../../shared.md").unwrap(),
        Some(home_dir.join("shared.md"))
    );
    assert!(
        matches!(
            resolve(context, &escaping),
            Err(biscuit_file::FileReferenceError::RelativeTreeEscape { ref base_dir, .. })
                if *base_dir == home_dir
        ),
        "{:?}",
        resolve(context, &escaping)
    );

    let unanchored = invocation.derive_source(&source.resolved_path).unwrap();
    let context = unanchored.file_resolution_context();
    assert_eq!(context.base_dir_origin(), &biscuit_file::BaseDirOrigin::Fallback);
    assert!(matches!(resolve(context, &escaping), Ok(Some(_))), "{:?}", resolve(context, &escaping));

    drop(guards);
}

/// A repository left mid-merge with `tracked.txt` unmerged.
fn repo_with_merge_conflict() -> TempDir {
    let fixture = TempDir::new().unwrap();
    init_repo(fixture.path());
    fs::write(fixture.path().join("tracked.txt"), "base\n").unwrap();
    git(fixture.path(), &["add", "tracked.txt"]);
    git(fixture.path(), &["commit", "-q", "-m", "base"]);
    git(fixture.path(), &["checkout", "-q", "-b", "theirs"]);
    fs::write(fixture.path().join("tracked.txt"), "theirs\n").unwrap();
    git(fixture.path(), &["commit", "-q", "-am", "theirs"]);
    git(fixture.path(), &["checkout", "-q", "main"]);
    fs::write(fixture.path().join("tracked.txt"), "ours\n").unwrap();
    git(fixture.path(), &["commit", "-q", "-am", "ours"]);
    let merge = Command::new("git")
        .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.com"])
        .args(["merge", "-q", "theirs"])
        .current_dir(fixture.path())
        .output()
        .expect("run git merge in the fixture");
    assert!(!merge.status.success(), "the merge must stop on a conflict: {merge:?}");
    fixture
}

/// `ctx.merge_conflicts` and `current.merge_conflicts` read the index, not the
/// launch `GitInfo`, whose summary request carries no per-file changes.
#[test]
fn merge_conflicts_are_observed_from_the_index_eagerly_and_lazily() {
    let fixture = repo_with_merge_conflict();
    let requirements =
        darkmatter::markdown::compose::ContextRequirements::for_content("{{ ctx.merge_conflicts }}");
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), fixture.path()).unwrap();

    let context = invocation.begin_document_epoch().capture_launch_context(&requirements);
    assert_eq!(context.get("merge_conflicts"), Some(&serde_json::json!(["tracked.txt"])));
    assert!(context.diagnostics().is_empty(), "{:?}", context.diagnostics());

    assert_eq!(
        observed(invocation.current_provider().refresh("merge_conflicts")),
        serde_json::json!(["tracked.txt"])
    );
}

/// A minimal non-bare repository written directly, with `config` as its
/// `.git/config`: enough for discovery, without spawning `git`.
fn write_git_dir(root: &Path, config: &str) {
    let git = root.join(".git");
    fs::create_dir_all(git.join("objects")).unwrap();
    fs::create_dir_all(git.join("refs/heads")).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(git.join("config"), config).unwrap();
}

const HEALTHY_GIT_CONFIG: &str = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n";

/// Lifecycle writes are bounded by a successful observation only: a healthy
/// repository gives its top, an observed absence the launch directory, and a
/// failed discovery refuses the run with the launch directory and the cause.
#[test]
fn lifecycle_mutation_root_refuses_a_failed_launch_discovery_and_only_that() {
    let healthy = TempDir::new().unwrap();
    write_git_dir(healthy.path(), HEALTHY_GIT_CONFIG);
    let launch = healthy.path().join("package");
    fs::create_dir_all(&launch).unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch).unwrap();
    let root = lifecycle_mutation_root(Some(&invocation), invocation.launch_file_resolution_context())
        .expect("a healthy repository bounds lifecycle writes");
    assert_eq!(canonical_key(root), canonical_key(healthy.path()), "the working-tree top");

    let outside = TempDir::new().unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), outside.path()).unwrap();
    assert!(invocation.launch_repository().is_absent(), "fixture precondition: no enclosing repository");
    let root = lifecycle_mutation_root(Some(&invocation), invocation.launch_file_resolution_context())
        .expect("an observed absence falls back to the launch directory");
    assert_eq!(canonical_key(root), canonical_key(outside.path()), "the launch directory");

    let corrupt = TempDir::new().unwrap();
    write_git_dir(corrupt.path(), "[core\n garbage = = =\n");
    let launch = corrupt.path().join("package");
    fs::create_dir_all(&launch).unwrap();
    let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), &launch).unwrap();
    let failure = invocation.launch_discovery_failure().expect("fixture precondition: discovery fails").to_string();
    let error = lifecycle_mutation_root(Some(&invocation), invocation.launch_file_resolution_context())
        .expect_err("a failed discovery is not an observed absence");
    let crate::composition::CompositionError::LaunchRepositoryUnreadable { launch_dir, source } = &error else {
        panic!("expected LaunchRepositoryUnreadable, got {error:?}");
    };
    assert_eq!(launch_dir, &launch);
    assert_eq!(source.to_string(), failure);
    let message = error.to_string();
    assert!(message.contains(&launch.display().to_string()), "names the launch directory: {message}");
    assert!(message.contains(&failure), "names the cause: {message}");
    assert_eq!(crate::diagnostics::Diagnostic::code(&error), "io.read_failed");

    // A caller without an invocation has no observation to check.
    let context = invocation.launch_file_resolution_context();
    assert_eq!(
        lifecycle_mutation_root(None, context).unwrap(),
        context.launch_scope().local_root()
    );
}

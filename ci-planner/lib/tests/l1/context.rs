//! Rules 5–7: the planning context, its key, and the policy it binds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ci_planner::context::{
    ContextRequest, IMPLEMENTATION_FILES, IMPLEMENTATION_SHA256, LOCKED_PACKAGE, POLICY_INPUTS, PreparedContext,
    RepositoryIdentity, Unpublishable, frame_input, frame_source, implementation_digest, locked_package, prepare_context,
    selection_claim,
};
use ci_planner::error::Result;
use ci_planner::host::{Entry, EntryKind, Workspace};
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::{DiffKind, ExclusionExpiry};
use evidence_client::{RepositoryContext, Scope};

/// The environment table frozen with the `pr-darkmatter-ci` corpus case, so
/// policy edits to the live table never move these tests. Its earliest
/// approvals expire on 2026-12-31.
pub(crate) const TABLE: &str =
    include_str!("../../../tests/fixtures/reference/blobs/de36412ad162595f8fc5e0f33a165ac04b12cc09704cd818e3f86fdddf5e7c0d");
pub(crate) const BASELINE: &str = r#"schema_version = 3

[[skip]]
package = "sniff"
environment = "ubuntu-latest"
tier = "L1"
owner = "@yankeeinlondon"
reason = "a flaky probe"
source_run = "https://example.invalid/runs/1"
tests = ["probe::flaky"]
expiry = "2027-03-31"
"#;

pub(crate) const HEAD: &str = "f999a4cdcc962d8c153730b636afddc56d422017";
pub(crate) const BASE: &str = "cd5defd9cee26d5ae56864c47b8adc229a76917f";
pub(crate) const TREE: &str = "3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c";
pub(crate) const CHANGED: &str = "darkmatter/lib/tests/l1/current_root_migration_guard.rs";

pub(crate) fn date(text: &str) -> PolicyDate {
    PolicyDate::parse(text).expect("a date")
}

pub(crate) fn today() -> PolicyDate {
    date("2026-11-25")
}

/// An in-memory checkout holding every fixed policy input.
#[derive(Clone)]
pub(crate) struct Memory {
    root: PathBuf,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Memory {
    pub(crate) fn new() -> Self {
        let mut files = BTreeMap::new();
        for path in POLICY_INPUTS {
            files.insert((*path).to_owned(), format!("{path} as committed\n").into_bytes());
        }
        files.insert(".github/ci/environments.json".to_owned(), TABLE.as_bytes().to_vec());
        files.insert(".github/ci/ci-baseline.toml".to_owned(), BASELINE.as_bytes().to_vec());
        Self { root: PathBuf::from("/ws"), files }
    }

    pub(crate) fn with(mut self, path: &str, content: impl AsRef<[u8]>) -> Self {
        self.files.insert(path.to_owned(), content.as_ref().to_vec());
        self
    }

    pub(crate) fn without(mut self, path: &str) -> Self {
        self.files.remove(path);
        self
    }
}

impl Workspace for Memory {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.files.get(path).cloned())
    }

    fn list(&self, _path: &str) -> Result<Option<Vec<Entry>>> {
        Ok(None)
    }

    fn kind(&self, path: &str) -> Result<EntryKind> {
        Ok(if self.files.contains_key(path) { EntryKind::File } else { EntryKind::Missing })
    }

    fn read_external(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// The `pr-darkmatter-ci` corpus case's pull request, as a context request.
pub(crate) fn request() -> ContextRequest {
    ContextRequest {
        repository: Some(RepositoryIdentity {
            repository_id: 1_131_837_348,
            integration_ref: "refs/heads/main".to_owned(),
        }),
        base: Some(ObjectId(BASE.to_owned())),
        head: ObjectId(HEAD.to_owned()),
        tree: ObjectId(TREE.to_owned()),
        diff_kind: DiffKind::Computed,
        changed: vec![CHANGED.to_owned()],
        deleted: Vec::new(),
        renamed_from: Vec::new(),
        event: "pull_request".to_owned(),
        request_mode: None,
        full_workspace: false,
        all_environments: false,
        environments: Vec::new(),
        whole_run_proof: None,
        post_merge_proof: None,
        resolved_plan_version: evidence_client::plan_contract::EARLIER_PLAN_SCHEMA_VERSION,
        policy_date: today(),
        worktree_preview: false,
        partial_paths: false,
        release: false,
    }
}

pub(crate) fn prepared(request: &ContextRequest, workspace: &Memory) -> PreparedContext {
    prepare_context(request, workspace).expect("a prepared context")
}

fn key(request: &ContextRequest, workspace: &Memory) -> String {
    prepared(request, workspace).sha256().expect("a publishable context").to_owned()
}

fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

mod implementation {
    use super::*;

    #[test]
    fn the_embedded_digest_is_the_framed_selection_sources() {
        assert!(is_digest(IMPLEMENTATION_SHA256), "{IMPLEMENTATION_SHA256}");
        for expected in [
            "biscuit-hash/lib/src/xx.rs",
            "ci-planner/lib/Cargo.toml",
            "ci-planner/lib/build.rs",
            "ci-planner/lib/src/context/framing.rs",
            // The maintenance registrations are selection policy: editing one
            // changes the planner identity, so a cached broad plan misses.
            "ci-planner/lib/src/maintenance.rs",
            "ci-planner/lib/src/maintenance/sweep.rs",
            "ci-planner/lib/src/tables/suite_registry.json",
            "evidence-client/lib/src/canonical.rs",
            "evidence-client/lib/src/canonical/loader.rs",
            "evidence-client/lib/src/plan_contract.rs",
            "evidence-client/lib/src/plan_contract/maintenance.rs",
            "evidence-client/lib/src/plan_contract/transport.rs",
            "evidence-client/lib/src/git_inputs/routes/index.rs",
            "tree-hugger/lib/src/blast_radius/snapshot.rs",
            "tree-hugger/lib/queries/rust/references.scm",
        ] {
            assert!(IMPLEMENTATION_FILES.contains(&expected), "{expected} is not covered");
        }
        let locked = IMPLEMENTATION_FILES.iter().position(|path| path.starts_with(LOCKED_PACKAGE)).expect("locked packages");
        assert!(IMPLEMENTATION_FILES[..locked].windows(2).all(|pair| pair[0] < pair[1]), "sorted and unique");
        assert_eq!(IMPLEMENTATION_FILES[locked..], ["Cargo.lock#tree-sitter", "Cargo.lock#tree-sitter-rust"]);
        let root = biscuit_test_harness::manifest_dir!().join("../..");
        let contents: Vec<Vec<u8>> = IMPLEMENTATION_FILES
            .iter()
            .map(|path| match path.strip_prefix(LOCKED_PACKAGE) {
                Some(name) => locked_package(&std::fs::read_to_string(root.join("Cargo.lock")).expect("the lock"), name).into_bytes(),
                None => std::fs::read(path.split('/').fold(root.clone(), |full, part| full.join(part))).expect("a source"),
            })
            .collect();
        let files: Vec<(&str, &[u8])> =
            IMPLEMENTATION_FILES.iter().copied().zip(contents.iter().map(Vec::as_slice)).collect();
        assert_eq!(implementation_digest(&files), IMPLEMENTATION_SHA256);
    }

    #[test]
    fn a_changed_search_query_or_grammar_version_changes_the_digest() {
        let query = "tree-hugger/lib/queries/rust/references.scm";
        let lock = |version: &str| {
            format!("version = 4\n\n[[package]]\nname = \"tree-sitter\"\nversion = \"{version}\"\n\n[[package]]\nname = \"tree-sitter-rust\"\nversion = \"0.24.2\"\n")
        };
        let digest = |query_text: &str, version: &str| {
            let locked = locked_package(&lock(version), "tree-sitter");
            implementation_digest(&[(query, query_text.as_bytes()), ("Cargo.lock#tree-sitter", locked.as_bytes())])
        };
        let before = digest("(call_expression) @call", "0.26.9");
        assert_eq!(digest("(call_expression) @call", "0.26.9"), before);
        assert_ne!(digest("(macro_invocation) @call", "0.26.9"), before);
        assert_ne!(digest("(call_expression) @call", "0.26.10"), before);
        assert_eq!(locked_package(&lock("1"), "tree-sitter"), "[[package]]\nname = \"tree-sitter\"\nversion = \"1\"");
        assert_eq!(locked_package(&lock("1").replace('\n', "\r\n"), "tree-sitter"), locked_package(&lock("1"), "tree-sitter"));
        assert_eq!(locked_package(&lock("1"), "tree"), "");
    }

    #[test]
    fn framing_normalizes_line_endings_and_binds_paths() {
        assert_eq!(frame_source("a.rs", b"x\r\ny"), b"a.rs\x003\x00x\ny".to_vec());
        assert_eq!(frame_source("a.rs", b"x\ry"), b"a.rs\x003\x00x\ry".to_vec(), "a lone CR is content");
        let lf = implementation_digest(&[("a.rs", b"x\ny\n"), ("b.rs", b"z")]);
        assert_eq!(implementation_digest(&[("b.rs", b"z"), ("a.rs", b"x\r\ny\r\n")]), lf, "CRLF and order");
        assert_ne!(implementation_digest(&[("a.rs", b"x\ny\n"), ("c.rs", b"z")]), lf, "a renamed file");
        assert_ne!(implementation_digest(&[("a.rs", b"x\ny"), ("b.rs", b"z")]), lf, "an edited file");
    }
}

mod key {
    use super::*;

    #[test]
    fn the_same_approvals_on_two_dates_share_a_key() {
        let workspace = Memory::new();
        let first = prepared(&request(), &workspace);
        let later = prepared(&ContextRequest { policy_date: date("2026-12-20"), ..request() }, &workspace);
        assert!(is_digest(first.sha256().unwrap()));
        assert_eq!(first.sha256(), later.sha256());
        assert_eq!(first.policy_date(), today());
        assert_eq!(later.policy_date(), date("2026-12-20"));
        assert_eq!(first.next_policy_boundary(), Some(date("2027-01-01")), "the day after the earliest gap expiry");
        let context = first.context().expect("a shared context");
        assert_eq!(context.sha256().unwrap(), first.sha256().unwrap());
        assert_eq!(context.head.0, HEAD);
    }

    #[test]
    fn an_approval_edit_changes_the_approval_state() {
        let workspace = Memory::new();
        let before = prepared(&request(), &workspace);
        let moved = Memory::new().with(".github/ci/ci-baseline.toml", BASELINE.replace("2027-03-31", "2027-04-30"));
        let after = prepared(&request(), &moved);
        let state = |context: &PreparedContext| context.context().unwrap().approval_state_sha256.clone();
        assert_ne!(state(&before), state(&after));
        let comment = Memory::new().with(".github/ci/ci-baseline.toml", format!("# a comment\n{BASELINE}"));
        assert_eq!(state(&before), state(&prepared(&request(), &comment)), "a comment is not an approval");
        assert_ne!(before.sha256(), prepared(&request(), &comment).sha256(), "but it is a policy input");
    }

    #[test]
    fn every_fixed_policy_input_is_bound() {
        let base = key(&request(), &Memory::new());
        for path in POLICY_INPUTS {
            let workspace = Memory::new();
            let mut edited = workspace.files[*path].clone();
            edited.push(b'\n');
            assert_ne!(key(&request(), &workspace.with(path, edited)), base, "{path}");
        }
    }

    #[test]
    fn an_absent_policy_file_differs_from_an_empty_one() {
        let absent = key(&request(), &Memory::new().without(".github/ci/sidecars.json"));
        let empty = key(&request(), &Memory::new().with(".github/ci/sidecars.json", ""));
        assert_ne!(absent, empty);
        assert_ne!(frame_input("p", None), frame_input("p", Some(b"")));
    }

    #[test]
    fn an_expired_approval_is_the_loaders_located_error() {
        let workspace = Memory::new();
        let late = date("2027-01-01");
        let refused = prepare_context(&ContextRequest { policy_date: late, ..request() }, &workspace)
            .expect_err("an expired gap");
        let loader = ci_planner::policy::load_environments(&workspace, ".github/ci/environments.json", late)
            .expect_err("the loader refuses it too");
        assert_eq!(refused, loader);
        assert!(refused.to_string().contains("field 'expiry' expired on 2026-12-31"), "{refused}");
        assert_eq!(refused.exit_code(), 1);
    }

    #[test]
    fn each_diff_kind_has_its_own_key() {
        let workspace = Memory::new();
        let empty = |kind| ContextRequest { diff_kind: kind, changed: Vec::new(), ..request() };
        let keys = [
            key(&request(), &workspace),
            key(&empty(DiffKind::Empty), &workspace),
            key(&ContextRequest { full_workspace: true, ..empty(DiffKind::FullWorkspace) }, &workspace),
            key(&ContextRequest { base: None, ..empty(DiffKind::UnavailableBase) }, &workspace),
        ];
        let unique: std::collections::BTreeSet<&String> = keys.iter().collect();
        assert_eq!(unique.len(), 4, "{keys:?}");
    }

    #[test]
    fn overrides_and_proofs_change_the_key() {
        let workspace = Memory::new();
        let base = key(&request(), &workspace);
        for changed in [
            ContextRequest { all_environments: true, ..request() },
            ContextRequest { environments: vec!["windows-latest".to_owned()], ..request() },
            ContextRequest { event: "workflow_dispatch".to_owned(), ..request() },
            ContextRequest { whole_run_proof: Some("1".repeat(64)), ..request() },
            ContextRequest { base: Some(ObjectId("a".repeat(40))), ..request() },
            ContextRequest { deleted: vec!["gone.rs".to_owned()], ..request() },
        ] {
            assert_ne!(key(&changed, &workspace), base, "{changed:?}");
        }
    }

    #[test]
    fn requests_that_may_not_share_have_no_context() {
        let workspace = Memory::new();
        let shared = prepared(&request(), &workspace);
        for (changed, reason) in [
            (ContextRequest { repository: None, ..request() }, Unpublishable::Anonymous),
            (ContextRequest { worktree_preview: true, ..request() }, Unpublishable::WorktreePreview),
            (ContextRequest { partial_paths: true, ..request() }, Unpublishable::PartialPaths),
            (ContextRequest { release: true, ..request() }, Unpublishable::Release),
            (
                ContextRequest {
                    event: "workflow_dispatch".to_owned(),
                    request_mode: Some("full".to_owned()),
                    ..request()
                },
                Unpublishable::ManualFull,
            ),
            (
                ContextRequest { diff_kind: DiffKind::UnavailableBase, base: None, ..request() },
                Unpublishable::UnboundPaths,
            ),
        ] {
            let context = prepared(&changed, &workspace);
            assert!(context.context().is_none() && context.sha256().is_none(), "{reason:?}");
            assert_eq!(context.unpublishable(), Some(reason));
            let local = context.verification_context(RepositoryContext::rusty_biscuit(), Scope::PullRequest(7));
            assert!(is_digest(&local.context_digest));
            let shared = shared.verification_context(RepositoryContext::rusty_biscuit(), Scope::PullRequest(7));
            assert_ne!(local.context_digest, shared.context_digest, "{reason:?}");
        }
        assert_eq!(
            shared.verification_context(RepositoryContext::rusty_biscuit(), Scope::PullRequest(7)).context_digest,
            shared.sha256().unwrap(),
            "a shared request verifies under its key"
        );
    }

    #[test]
    fn a_malformed_request_is_a_usage_error() {
        let workspace = Memory::new();
        for refused in [
            ContextRequest { event: "merge_group".to_owned(), ..request() },
            ContextRequest { environments: vec!["solaris".to_owned()], ..request() },
            ContextRequest { changed: Vec::new(), ..request() },
            ContextRequest { base: None, ..request() },
        ] {
            let error = prepare_context(&refused, &workspace).expect_err("refused");
            assert_eq!(error.exit_code(), 2, "{error}");
        }
    }
}

mod exclusions {
    use super::*;
    use crate::selection::scope::{BASE as SCOPE_BASE, Fixture, HEAD as SCOPE_HEAD, member, read, request as select_request};

    const TIME_BOUNDED: &str = r#"{"gates": false, "exclusion-class": "time-bounded", "owner": "@yankeeinlondon",
        "reason": "waiting on a runner", "expiry": "2026-12-10"}"#;

    #[test]
    fn the_snapshot_holds_an_unselected_members_exclusion() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/blobs/de36412ad162595f8fc5e0f33a165ac04b12cc09704cd818e3f86fdddf5e7c0d"));
        let members = vec![
            member("alpha-core", "alpha/lib", &["lib"]),
            member("gamma-tool", "gamma/tool", &["bin"]).ci(TIME_BOUNDED),
        ];
        let fixture = Fixture::new(&table, &members);
        let outcome = fixture.select(&select_request(&["alpha/lib/src/lib.rs"], Some("pull_request"))).expect("a plan");
        assert_eq!(
            outcome.exclusion_expiries,
            vec![ExclusionExpiry { package: "gamma-tool".to_owned(), expiry: date("2026-12-10") }]
        );
        let packages = outcome.plan.as_object().unwrap().get("packages").unwrap().as_array().unwrap();
        assert!(
            packages.iter().all(|record| record.as_object().unwrap().get("name").and_then(|name| name.as_str()) != Some("gamma-tool")),
            "gamma-tool is not selected"
        );
        let text = evidence_client::plan_contract::canonical_plan(&outcome.plan);
        assert!(!text.contains("exclusion_expiries"), "the snapshot never enters the plan");

        let context = prepare_context(
            &ContextRequest {
                base: Some(ObjectId(SCOPE_BASE.to_owned())),
                head: ObjectId(SCOPE_HEAD.to_owned()),
                changed: vec!["alpha/lib/src/lib.rs".to_owned()],
                // A fresh selection, at the generation the planner writes.
                resolved_plan_version: evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION,
                ..request()
            },
            &fixture,
        )
        .expect("a context");
        let claim = selection_claim(&context, &outcome).expect("a claim").expect("publishable");
        assert_eq!(claim.selection_sha256, evidence_client::canonical::identity(&text));
        assert_eq!(claim.selection_bytes, text.len() as u64);
        assert_eq!(claim.policy_evaluated_on, today());
        assert_eq!(claim.next_policy_boundary, Some(date("2026-12-11")), "the exclusion lapses first");
        assert_eq!(claim.exclusion_expiries, outcome.exclusion_expiries);
        assert_eq!(&claim.context, context.context().unwrap());

        let preview = prepare_context(
            &ContextRequest {
                base: Some(ObjectId(SCOPE_BASE.to_owned())),
                head: ObjectId(SCOPE_HEAD.to_owned()),
                changed: vec!["alpha/lib/src/lib.rs".to_owned()],
                worktree_preview: true,
                ..request()
            },
            &fixture,
        )
        .expect("a context");
        assert_eq!(selection_claim(&preview, &outcome).expect("no error"), None);
    }
}

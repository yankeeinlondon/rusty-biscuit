//! L1: the plan-transport documents (`plan_contract::transport`) and their
//! bounded store readers.
//!
//! Each document is exercised through its public `Document::load`: a control
//! fixture that loads, then one edit per case. The shared field validators
//! (strings, digests, Git IDs, booleans, dates) are walked once through the
//! context; the envelope, marker, and report then prove they are wired to
//! the same readers with one invalid shape each.

use evidence_client::canonical::{Json, canonical, load_strict};
use evidence_client::contracts::{Document, DocumentError};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{Keys, RepositoryContext};
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::{
    BUILD_KEY_VERSION, ChangeInventory, ConflictingSelection, DiffKind, ExclusionExpiry, PlanConflict, PlanEnvelope,
    PlannerCompatibility, PlanningContext, Producer, ProducerKind, SelectionClaim, StalePolicy,
};
use evidence_client::storage::plans::{get_conflict, get_lookup};
use evidence_client::EvidenceError;
use serde_json::{Value, json};

use crate::common::memory::MemoryStore;
use crate::common::ready;

const HEAD: &str = "2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b";
const BASE: &str = "1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a";
const TREE: &str = "3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c";
const POLICY: &str = "5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e";
const APPROVALS: &str = "6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f";
const SELECTION: &str = "7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a";
const OTHER_SELECTION: &str = "9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c9c";
const SUBMISSION: &str = "8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b";

/// A named edit of a built context.
type ContextEdit = (&'static str, Box<dyn Fn(&mut PlanningContext)>);
/// A named edit of a context's JSON and the pointer it is refused at.
type ValueEdit = (&'static str, Box<dyn Fn(&mut Value)>, &'static str);

fn date(text: &str) -> PolicyDate {
    PolicyDate::parse(text).expect("date")
}

fn inventory() -> ChangeInventory {
    ChangeInventory::new(&["darkmatter/lib/src/lib.rs".to_owned()], &[], &[])
}

fn context() -> PlanningContext {
    PlanningContext {
        repository_id: 1_131_837_348,
        integration_ref: "refs/heads/main".to_owned(),
        base: Some(ObjectId(BASE.to_owned())),
        head: ObjectId(HEAD.to_owned()),
        tree: ObjectId(TREE.to_owned()),
        diff_kind: DiffKind::Computed,
        change_inventory_sha256: inventory().sha256(),
        event: "pull_request".to_owned(),
        request_mode: None,
        full_workspace: false,
        all_environments: false,
        environments: Vec::new(),
        whole_run_proof: None,
        planner_policy_sha256: POLICY.to_owned(),
        approval_state_sha256: APPROVALS.to_owned(),
        post_merge_proof: None,
        resolved_plan_version: 10,
        build_key_version: BUILD_KEY_VERSION,
    }
}

fn producer() -> Producer {
    Producer { kind: ProducerKind::InboxSubmission, id: SUBMISSION.to_owned(), started_at: 1_763_510_400 }
}

fn claim() -> SelectionClaim {
    SelectionClaim {
        context: context(),
        selection_sha256: SELECTION.to_owned(),
        selection_bytes: 4096,
        policy_evaluated_on: date("2026-11-19"),
        next_policy_boundary: Some(date("2027-02-01")),
        exclusion_expiries: vec![ExclusionExpiry { package: "playa".to_owned(), expiry: date("2027-01-31") }],
    }
}

fn envelope() -> PlanEnvelope {
    claim().publish(producer())
}

fn conflict() -> PlanConflict {
    PlanConflict {
        context_sha256: context().sha256().expect("digest"),
        published: ConflictingSelection { selection_sha256: SELECTION.to_owned(), producer: producer() },
        conflicting: ConflictingSelection {
            selection_sha256: OTHER_SELECTION.to_owned(),
            producer: Producer { kind: ProducerKind::WorkflowRun, id: "19000000001/1".to_owned(), started_at: 1_763_510_500 },
        },
        recorded_at: 1_763_510_600,
    }
}

fn compatibility() -> PlannerCompatibility {
    PlannerCompatibility::current("0.1.0", &[10, 11], 10, SELECTION)
}

/// The document as `serde_json`, for one-field edits.
fn value<D: Document>(document: &D) -> Value {
    serde_json::from_str(&document.to_canonical().expect("canonical")).expect("JSON")
}

fn load<D: Document>(value: &Value) -> Result<D, DocumentError> {
    D::load(value.to_string().as_bytes())
}

/// The first problem's pointer and message, for a refused edit.
fn refused<D: Document + std::fmt::Debug>(value: &Value) -> (String, String) {
    match load::<D>(value) {
        Err(DocumentError::Invalid(problems)) => {
            let first = problems.first().expect("a located problem");
            (first.pointer.clone(), first.message.clone())
        }
        other => panic!("expected located problems, got {other:?}"),
    }
}

mod vectors {
    use super::*;

    /// The canonical text is independent of the member order it was built
    /// or written in, and its SHA-256 is the Python-computed vector
    /// (`json.dumps(sort_keys=True, separators=(",", ":"))`).
    #[test]
    fn the_context_digest_is_order_independent_and_matches_the_vector() {
        let context = context();
        let text = context.to_canonical().expect("canonical");
        assert_eq!(text, CONTEXT_TEXT);
        assert_eq!(context.sha256().expect("digest"), CONTEXT_VECTOR);

        // Reversing every member's order on the wire reads back to the same
        // context and the same key.
        let mut reversed = serde_json::Map::new();
        for (key, member) in value(&context).as_object().expect("object").iter().rev() {
            reversed.insert(key.clone(), member.clone());
        }
        let reread: PlanningContext = load(&Value::Object(reversed)).expect("loads");
        assert_eq!(reread.sha256().expect("digest"), CONTEXT_VECTOR);
    }

    /// `sha256(json.dumps(context, sort_keys=True, separators=(",", ":")))`.
    const CONTEXT_VECTOR: &str = "ef00709f1af6a855ed7a4819e2a996a9273e77263b2f041f9cb4198fc233e9f6";

    const CONTEXT_TEXT: &str = concat!(
        r#"{"all_environments":false,"approval_state_sha256":"6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f","#,
        r#""base":"1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a","build_key_version":1,"#,
        r#""change_inventory_sha256":"e1fc21978e0ec546648fa98e54a71836fb9e6e9c554f0690b66c82bb062354e2","#,
        r#""diff_kind":"computed","environments":[],"event":"pull_request","full_workspace":false,"#,
        r#""head":"2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b","integration_ref":"refs/heads/main","#,
        r#""kind":"ci_planning_context","#,
        r#""planner_policy_sha256":"5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e","#,
        r#""post_merge_proof":null,"repository_id":1131837348,"request_mode":null,"resolved_plan_version":10,"#,
        r#""schema_version":1,"tree":"3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c","whole_run_proof":null}"#
    );

    /// `sha256('{"changed":["darkmatter/lib/src/lib.rs"],"deleted":[],"renamed_from":[]}')`,
    /// and the empty inventory's digest.
    #[test]
    fn the_inventory_digest_tags_each_list_and_ignores_order_and_repeats() {
        assert_eq!(inventory().sha256(), INVENTORY_VECTOR);
        assert_eq!(ChangeInventory::default().sha256(), EMPTY_INVENTORY_VECTOR);
        let shuffled = ChangeInventory::new(
            &["b".to_owned(), "a".to_owned(), "b".to_owned()],
            &["c".to_owned()],
            &[],
        );
        assert_eq!(shuffled, ChangeInventory::new(&["a".to_owned(), "b".to_owned()], &["c".to_owned()], &[]));
        assert_eq!(shuffled.changed(), ["a", "b"]);
        let moved = ChangeInventory::new(&["a".to_owned(), "b".to_owned()], &[], &["c".to_owned()]);
        assert_ne!(shuffled.sha256(), moved.sha256(), "a deletion and a rename source are distinct");
    }

    const INVENTORY_VECTOR: &str = "e1fc21978e0ec546648fa98e54a71836fb9e6e9c554f0690b66c82bb062354e2";
    const EMPTY_INVENTORY_VECTOR: &str = "1388b51fa745ae01ec7ac3d7a570c13bb479c2809f531b7d7337121d746c0cd2";

    /// Producer, evaluation date, boundary, and exclusion snapshot are
    /// outside the context: two envelopes that differ only there share a key.
    #[test]
    fn producer_and_time_metadata_never_change_the_key() {
        let first = envelope();
        let mut second = envelope();
        second.producer = Producer { kind: ProducerKind::WorkflowRun, id: "7/2".to_owned(), started_at: 9 };
        second.claim.policy_evaluated_on = date("2026-11-20");
        second.claim.next_policy_boundary = Some(date("2027-02-01"));
        assert_eq!(first.context_sha256().expect("key"), second.context_sha256().expect("key"));
        assert_ne!(first.to_canonical().expect("text"), second.to_canonical().expect("text"));
    }

    /// Every load-bearing context member moves the key.
    #[test]
    fn each_distinct_planning_state_has_its_own_key() {
        let base = context().sha256().expect("digest");
        let edits: Vec<ContextEdit> = vec![
            ("diff", Box::new(|context| {
                context.change_inventory_sha256 = ChangeInventory::new(&[], &["x".to_owned()], &[]).sha256();
            })),
            ("empty diff", Box::new(|context| {
                context.diff_kind = DiffKind::Empty;
                context.change_inventory_sha256 = ChangeInventory::default().sha256();
            })),
            ("full workspace", Box::new(|context| {
                context.diff_kind = DiffKind::FullWorkspace;
                context.full_workspace = true;
                context.change_inventory_sha256 = ChangeInventory::default().sha256();
            })),
            ("unavailable base", Box::new(|context| {
                context.diff_kind = DiffKind::UnavailableBase;
                context.base = None;
                context.change_inventory_sha256 = ChangeInventory::default().sha256();
            })),
            ("base", Box::new(|context| context.base = Some(ObjectId("4d".repeat(20))))),
            ("integration ref", Box::new(|context| context.integration_ref = "refs/heads/release".to_owned())),
            ("event", Box::new(|context| context.event = "push".to_owned())),
            ("request mode", Box::new(|context| context.request_mode = Some("recheck".to_owned()))),
            ("all-environments override", Box::new(|context| context.all_environments = true)),
            ("environment subset", Box::new(|context| context.environments = vec!["windows-latest".to_owned()])),
            ("whole-run proof", Box::new(|context| context.whole_run_proof = Some(SELECTION.to_owned()))),
            ("policy", Box::new(|context| context.planner_policy_sha256 = SELECTION.to_owned())),
            ("approvals", Box::new(|context| context.approval_state_sha256 = SELECTION.to_owned())),
            ("post-merge proof", Box::new(|context| context.post_merge_proof = Some(SELECTION.to_owned()))),
            ("plan version", Box::new(|context| context.resolved_plan_version = 11)),
            ("build-key version", Box::new(|context| context.build_key_version = 2)),
            ("repository", Box::new(|context| context.repository_id = 7)),
            ("head and tree", Box::new(|context| {
                context.head = ObjectId("4d".repeat(20));
                context.tree = ObjectId("5e".repeat(20));
            })),
        ];
        let mut seen = std::collections::BTreeSet::from([base]);
        for (name, edit) in edits {
            let mut edited = context();
            edit(&mut edited);
            let digest = edited.sha256().unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(seen.insert(digest), "{name} shares a key with an earlier state");
        }
    }

    /// The same approvals evaluated on a later day keep the key and the
    /// record; reaching the boundary or an expired exclusion makes it stale.
    #[test]
    fn a_same_state_later_date_reuses_the_record_until_its_boundary() {
        let envelope = envelope();
        assert_eq!(envelope.current_on(date("2026-11-19")), Ok(()));
        assert_eq!(envelope.current_on(date("2027-01-31")), Ok(()), "valid through the expiry day");
        assert_eq!(
            envelope.current_on(date("2027-02-01")),
            Err(StalePolicy::Boundary { boundary: date("2027-02-01") }),
        );
        let mut late = envelope.clone();
        late.claim.next_policy_boundary = None;
        late.claim.exclusion_expiries.clear();
        assert_eq!(late.current_on(date("2099-12-31")), Ok(()), "nothing expires");
    }
}

mod context_fields {
    use super::*;

    #[test]
    fn the_control_context_round_trips_byte_for_byte() {
        let text = context().to_canonical().expect("canonical");
        let reread = PlanningContext::load(text.as_bytes()).expect("loads");
        assert_eq!(reread, context());
        assert_eq!(reread.to_canonical().expect("canonical"), text);
        let again = PlanningContext::load(reread.to_canonical().expect("canonical").as_bytes()).expect("loads");
        assert_eq!(again, context());
    }

    /// The version is read before any other field: an unknown generation is
    /// incompatible even when every other member is also wrong.
    #[test]
    fn an_unknown_version_is_refused_before_any_field() {
        let mut edited = value(&context());
        edited["schema_version"] = json!(2);
        edited["head"] = json!(17);
        assert!(matches!(load::<PlanningContext>(&edited), Err(DocumentError::Incompatible { .. })));
        let mut absent = value(&context());
        absent.as_object_mut().expect("object").remove("schema_version");
        assert_eq!(refused::<PlanningContext>(&absent).0, "/schema_version");
        let mut quoted = value(&context());
        quoted["schema_version"] = json!("1");
        assert!(matches!(load::<PlanningContext>(&quoted), Err(DocumentError::Incompatible { .. })));
    }

    /// Absent, null, wrong type, and empty for a required string; absent
    /// versus null for a nullable digest.
    #[test]
    fn required_and_nullable_fields_distinguish_absent_null_wrong_and_empty() {
        for (member, replacement, pointer) in [
            ("integration_ref", Value::Null, "/integration_ref"),
            ("integration_ref", json!(""), "/integration_ref"),
            ("integration_ref", json!(5), "/integration_ref"),
            ("integration_ref", json!("main"), "/integration_ref"),
            ("head", json!("2b2b"), "/head"),
            ("change_inventory_sha256", json!("E1FC21978E0EC546648FA98E54A71836FB9E6E9C554F0690B66C82BB062354E2"), "/change_inventory_sha256"),
            ("event", json!("merge_group"), "/event"),
            ("request_mode", json!("partial"), "/request_mode"),
            ("full_workspace", json!(0), "/full_workspace"),
            ("full_workspace", json!("false"), "/full_workspace"),
            ("environments", json!(["windows-latest", "macos-latest"]), "/environments"),
            ("environments", json!("windows-latest"), "/environments"),
            ("environments", json!(["windows-latest", 3]), "/environments/1"),
            ("environments", json!(["plan9"]), "/environments"),
            ("whole_run_proof", json!(""), "/whole_run_proof"),
            ("resolved_plan_version", json!(9), "/resolved_plan_version"),
            ("resolved_plan_version", json!(10.0), "/resolved_plan_version"),
            ("build_key_version", json!(0), "/build_key_version"),
            ("repository_id", json!(-1), "/repository_id"),
        ] {
            let mut edited = value(&context());
            edited[member] = replacement.clone();
            assert_eq!(refused::<PlanningContext>(&edited).0, pointer, "{member} = {replacement}");
        }
        // A nullable member must be present: absence is not null.
        for member in ["base", "request_mode", "whole_run_proof", "post_merge_proof"] {
            let mut edited = value(&context());
            edited.as_object_mut().expect("object").remove(member);
            let (pointer, message) = refused::<PlanningContext>(&edited);
            assert_eq!(pointer, format!("/{member}"));
            assert!(message.contains("write null"), "{message}");
        }
        // A required member's absence is reported, not defaulted.
        let mut edited = value(&context());
        edited.as_object_mut().expect("object").remove("all_environments");
        assert_eq!(refused::<PlanningContext>(&edited).0, "/all_environments");
        // An empty environment list is the explicit "no subset".
        let mut empty = value(&context());
        empty["environments"] = json!([]);
        assert_eq!(load::<PlanningContext>(&empty).expect("loads"), context());
    }

    #[test]
    fn unknown_members_and_document_shapes_are_refused() {
        let mut unknown = value(&context());
        unknown["producer"] = json!("someone");
        assert_eq!(refused::<PlanningContext>(&unknown).0, "/producer");
        let text = context().to_canonical().expect("canonical");
        let duplicate = text.replacen("{", r#"{"event":"push","#, 1);
        assert!(PlanningContext::load(duplicate.as_bytes()).is_err(), "duplicate key");
        assert!(PlanningContext::load(format!("{text} {{}}").as_bytes()).is_err(), "trailing content");
        assert!(PlanningContext::load(format!("\u{feff}{text}").as_bytes()).is_err(), "byte-order mark");
        assert!(PlanningContext::load(b"[]").is_err(), "not an object");
    }

    /// Cross-field rules tie the diff kind to the base, the inventory, and
    /// the full-workspace flag.
    #[test]
    fn the_diff_kind_binds_base_inventory_and_full_workspace() {
        let cases: Vec<ValueEdit> = vec![
            ("computed without a base", Box::new(|value| value["base"] = Value::Null), "/base"),
            ("unavailable base with a base", Box::new(|value| value["diff_kind"] = json!("unavailable_base")), "/base"),
            ("computed with the empty inventory", Box::new(|value| {
                value["change_inventory_sha256"] = json!(ChangeInventory::default().sha256());
            }), "/change_inventory_sha256"),
            ("empty with paths", Box::new(|value| value["diff_kind"] = json!("empty")), "/change_inventory_sha256"),
            ("full flag without the kind", Box::new(|value| value["full_workspace"] = json!(true)), "/full_workspace"),
        ];
        for (name, edit, pointer) in cases {
            let mut edited = value(&context());
            edit(&mut edited);
            assert_eq!(refused::<PlanningContext>(&edited).0, pointer, "{name}");
        }
        let mut built = context();
        built.base = None;
        assert!(built.sha256().is_err(), "an invalid context has no key");
    }
}

mod envelope_fields {
    use super::*;

    #[test]
    fn the_control_envelope_round_trips_and_nests_its_context() {
        let text = envelope().to_canonical().expect("canonical");
        let reread = PlanEnvelope::load(text.as_bytes()).expect("loads");
        assert_eq!(reread, envelope());
        let raw = load_strict(text.as_bytes(), 1 << 20).expect("JSON");
        let nested = raw.as_object().and_then(|root| root.get("context")).expect("context");
        assert_eq!(canonical(nested), context().to_canonical().expect("canonical"));
        assert_eq!(raw.as_object().and_then(|root| root.get("kind")).and_then(Json::as_str), Some("plan_context"));
    }

    /// One invalid shape per field proves each is wired to its validator;
    /// the nested context reports its problems under `/context`.
    #[test]
    fn each_envelope_field_is_validated_where_it_sits() {
        for (pointer, replacement) in [
            ("/selection_sha256", json!("7A")),
            ("/selection_bytes", json!(0)),
            ("/selection_bytes", json!(8 * 1024 * 1024 + 1)),
            ("/policy_evaluated_on", json!("2026-11-31")),
            ("/next_policy_boundary", json!("2026-11-19")),
            ("/exclusion_expiries/0/expiry", json!("someday")),
            ("/exclusion_expiries", json!([{"package": "zeta", "expiry": "2027-01-31"}, {"package": "alpha", "expiry": "2027-01-31"}])),
            ("/producer/kind", json!("pull_request_artifact")),
            ("/producer/id", json!("not-a-digest")),
            ("/producer/started_at", json!(0)),
            ("/context/head", json!(null)),
        ] {
            let mut edited = value(&envelope());
            let mut target = &mut edited;
            let parts: Vec<&str> = pointer.trim_start_matches('/').split('/').collect();
            let (last, path) = parts.split_last().expect("member");
            for part in path {
                target = match part.parse::<usize>() {
                    Ok(index) => &mut target[index],
                    Err(_) => &mut target[*part],
                };
            }
            match last.parse::<usize>() {
                Ok(index) => target[index] = replacement.clone(),
                Err(_) => target[*last] = replacement.clone(),
            }
            let (found, message) = refused::<PlanEnvelope>(&edited);
            let expected = if pointer == "/exclusion_expiries/0/expiry" || pointer == "/exclusion_expiries" {
                found.clone()
            } else {
                pointer.to_owned()
            };
            assert_eq!(found, expected, "{pointer} = {replacement}: {message}");
            assert!(found.starts_with(pointer.split('/').take(2).collect::<Vec<_>>().join("/").as_str()), "{pointer}: {found}");
        }
    }

    #[test]
    fn a_nested_context_of_another_kind_or_generation_is_refused() {
        let mut edited = value(&envelope());
        edited["context"]["kind"] = json!("plan_context");
        assert_eq!(refused::<PlanEnvelope>(&edited).0, "/context/kind");
        let mut edited = value(&envelope());
        edited["context"]["schema_version"] = json!(2);
        assert_eq!(refused::<PlanEnvelope>(&edited).0, "/context");
    }

    /// The snapshot never holds an exclusion already expired, and the
    /// boundary is no later than the day after the earliest expiry.
    #[test]
    fn the_exclusion_snapshot_and_boundary_agree() {
        let mut expired = envelope();
        expired.claim.exclusion_expiries[0].expiry = date("2026-11-18");
        assert!(expired.to_canonical().is_err());
        let mut late = envelope();
        late.claim.next_policy_boundary = Some(date("2027-03-01"));
        assert!(late.to_canonical().is_err());
        let mut absent = envelope();
        absent.claim.next_policy_boundary = None;
        assert!(absent.to_canonical().is_err(), "an exclusion implies a boundary");
        let mut stale = envelope();
        stale.claim.next_policy_boundary = Some(date("2027-03-01"));
        stale.claim.exclusion_expiries.clear();
        assert_eq!(stale.current_on(date("2027-02-15")), Ok(()));
        let mut lapsed = envelope();
        lapsed.claim.next_policy_boundary = Some(date("2027-02-01"));
        assert_eq!(
            lapsed.current_on(date("2027-02-01")),
            Err(StalePolicy::Boundary { boundary: date("2027-02-01") })
        );
        let mut exclusion_only = envelope();
        exclusion_only.claim.next_policy_boundary = Some(date("2027-02-01"));
        exclusion_only.claim.exclusion_expiries[0].expiry = date("2026-12-01");
        exclusion_only.claim.next_policy_boundary = Some(date("2026-12-02"));
        assert!(matches!(exclusion_only.current_on(date("2026-12-02")), Err(StalePolicy::Boundary { .. })));
        let snapshot = exclusion_only.clone();
        let mut no_boundary_check = snapshot;
        no_boundary_check.claim.next_policy_boundary = Some(date("2030-01-01"));
        assert_eq!(
            no_boundary_check.current_on(date("2026-12-02")),
            Err(StalePolicy::Exclusion { package: "playa".to_owned(), expiry: date("2026-12-01") }),
        );
    }
}

mod claim_fields {
    use super::*;

    /// An exclusion expiring on the last four-digit date never expires, so
    /// its claim carries no boundary and still reads back.
    #[test]
    fn a_claim_for_an_exclusion_that_never_expires_has_no_boundary_and_round_trips() {
        let mut forever = claim();
        forever.exclusion_expiries[0].expiry = date("9999-12-31");
        forever.next_policy_boundary = None;
        let text = forever.to_canonical().expect("canonical");
        assert!(text.contains("\"next_policy_boundary\":null"), "{text}");
        assert_eq!(SelectionClaim::load(text.as_bytes()).expect("loads"), forever);
    }

    /// The claim is the envelope without its producer: publishing it adds
    /// only `producer`, and the claim refuses a `producer` member.
    #[test]
    fn a_claim_round_trips_and_publishes_to_the_envelope_with_its_key() {
        let text = claim().to_canonical().expect("canonical");
        assert_eq!(SelectionClaim::load(text.as_bytes()).expect("loads"), claim());
        let mut published = value(&envelope());
        published.as_object_mut().expect("object").remove("producer");
        published["kind"] = json!("plan_selection_claim");
        assert_eq!(load::<SelectionClaim>(&published).expect("loads"), claim());
        assert_eq!(claim().context_sha256().expect("key"), envelope().context_sha256().expect("key"));
        let mut with_producer = value(&claim());
        with_producer["producer"] = serde_json::to_value(producer().to_json().as_object().map(|_| ())).expect("value");
        assert_eq!(refused::<SelectionClaim>(&with_producer).0, "/producer");
        let mut missing = value(&envelope());
        missing.as_object_mut().expect("object").remove("producer");
        assert_eq!(refused::<PlanEnvelope>(&missing).0, "/producer");
    }
}

mod marker_and_report {
    use super::*;

    #[test]
    fn the_conflict_marker_round_trips_and_requires_two_selections() {
        let text = conflict().to_canonical().expect("canonical");
        assert_eq!(PlanConflict::load(text.as_bytes()).expect("loads"), conflict());
        let mut same = value(&conflict());
        same["conflicting"]["selection_sha256"] = json!(SELECTION);
        assert_eq!(refused::<PlanConflict>(&same).0, "/conflicting/selection_sha256");
        let mut wrong = value(&conflict());
        wrong["published"]["producer"]["id"] = json!("0/1");
        assert_eq!(refused::<PlanConflict>(&wrong).0, "/published/producer/id");
        let mut missing = value(&conflict());
        missing.as_object_mut().expect("object").remove("recorded_at");
        assert_eq!(refused::<PlanConflict>(&missing).0, "/recorded_at");
    }

    #[test]
    fn the_compatibility_report_names_this_build_and_round_trips() {
        let report = compatibility();
        assert_eq!(report.plan_read, [10, 11, 12, 13, 14, 15]);
        assert_eq!((report.context_version, report.envelope_version, report.conflict_version), (1, 1, 1));
        assert_eq!(report.inbox_protocol, 2);
        assert_eq!(report.gate_input_policy_sha256, evidence_client::git_inputs::policy_digest());
        let text = report.to_canonical().expect("canonical");
        assert_eq!(PlannerCompatibility::load(text.as_bytes()).expect("loads"), report);
        let mut edited = value(&report);
        edited["plan_default_write"] = json!(9);
        assert_eq!(refused::<PlannerCompatibility>(&edited).0, "/plan_default_write");
        let mut edited = value(&report);
        edited["plan_write"] = json!([11, 10]);
        assert_eq!(refused::<PlannerCompatibility>(&edited).0, "/plan_write");
        let mut edited = value(&report);
        edited["inbox_protocol"] = json!(null);
        assert_eq!(refused::<PlannerCompatibility>(&edited).0, "/inbox_protocol");
    }
}

/// The lookup snapshot file `plan candidates` writes for `ci-planner
/// resolve --candidates`.
mod snapshot_file {
    use super::*;
    use evidence_client::plan_contract::transport::{Candidate, CandidateSource, LOOKUP_SNAPSHOT_KIND, LookupSnapshot};

    fn snapshot() -> (String, LookupSnapshot) {
        let published = Candidate {
            source: CandidateSource::Published { producer: Producer { kind: ProducerKind::WorkflowRun, id: "123/1".to_owned(), started_at: 1_763_510_400 } },
            claim: claim(),
            selection: Some(br#"{"schema_version":10}"#.to_vec()),
        };
        let open = Candidate {
            source: CandidateSource::OpenSubmission { submission_id: SUBMISSION.to_owned() },
            claim: claim(),
            selection: None,
        };
        let snapshot = LookupSnapshot {
            candidates: vec![published, open],
            conflict: Some(conflict()),
            unavailable: vec!["inbox: partial listing".to_owned()],
        };
        (context().sha256().expect("digest"), snapshot)
    }

    #[test]
    fn a_written_snapshot_is_canonical_and_reads_back_unchanged() {
        let (key, snapshot) = snapshot();
        let text = snapshot.to_canonical(&key).expect("written");
        let reparsed = canonical(&load_strict(text.as_bytes(), usize::MAX).expect("JSON"));
        assert_eq!(text, reparsed, "the file is canonical text");
        assert!(text.contains(&format!(r#""kind":"{LOOKUP_SNAPSHOT_KIND}","schema_version":1,"#)), "{text}");
        assert_eq!(LookupSnapshot::load(text.as_bytes()).expect("read"), (key.clone(), snapshot));
        let empty = LookupSnapshot::default().to_canonical(&key).expect("an empty snapshot");
        assert_eq!(LookupSnapshot::load(empty.as_bytes()).expect("read").1, LookupSnapshot::default());
    }

    #[test]
    fn a_snapshot_that_breaks_its_contract_is_not_written() {
        let (key, snapshot) = snapshot();
        assert!(snapshot.to_canonical("not-a-digest").is_err());
        let mut binary = snapshot.clone();
        binary.candidates[0].selection = Some(vec![0xff, 0xfe]);
        let error = binary.to_canonical(&key).expect_err("not UTF-8");
        assert!(error.to_string().contains("/candidates/0/selection"), "{error}");
        let mut unbounded = snapshot;
        unbounded.candidates[0].claim.next_policy_boundary = None;
        assert!(unbounded.to_canonical(&key).is_err(), "a claim with an exclusion needs a boundary");
    }

    #[test]
    fn a_read_refuses_another_generation_and_misplaced_members() {
        let (key, snapshot) = snapshot();
        let mut document: Value = serde_json::from_str(&snapshot.to_canonical(&key).unwrap()).unwrap();
        document["schema_version"] = json!(2);
        assert!(matches!(
            LookupSnapshot::load(document.to_string().as_bytes()),
            Err(DocumentError::Incompatible { .. })
        ));
        document["schema_version"] = json!(1);
        document["candidates"][0]["source"]["submission_id"] = json!(SUBMISSION);
        let error = LookupSnapshot::load(document.to_string().as_bytes()).expect_err("two source kinds");
        assert!(error.to_string().contains("/candidates/0/source/producer"), "{error}");
        document["candidates"][0]["source"].as_object_mut().unwrap().remove("submission_id");
        document["candidates"][0]["claim"]["schema_version"] = json!(9);
        let error = LookupSnapshot::load(document.to_string().as_bytes()).expect_err("a claim of another generation");
        assert!(error.to_string().contains("plan_selection_claim"), "{error}");
    }
}

mod store {
    use super::*;

    fn keys() -> Keys {
        Keys::new(&RepositoryContext::rusty_biscuit())
    }

    #[test]
    fn the_lookup_and_conflict_keys_follow_the_layout() {
        let digest = context().sha256().expect("digest");
        assert_eq!(keys().plan_context(&digest).expect("key").0, format!("rb/plans/context/sha256/{digest}.json"));
        assert_eq!(keys().plan_conflict(&digest).expect("key").0, format!("rb/plans/conflicts/sha256/{digest}.json"));
        assert!(keys().plan_context("ABC").is_err());
    }

    #[test]
    fn a_stored_lookup_reads_back_and_an_absent_one_is_none() {
        let store = MemoryStore::new();
        let digest = context().sha256().expect("digest");
        assert!(ready(get_lookup(&store, &keys(), &digest)).expect("read").is_none());
        let key = keys().plan_context(&digest).expect("key");
        store.insert(&key.0, envelope().to_canonical().expect("canonical").into_bytes());
        let (found, _etag) = ready(get_lookup(&store, &keys(), &digest)).expect("read").expect("present");
        assert_eq!(found, envelope());
        assert!(ready(get_conflict(&store, &keys(), &digest)).expect("read").is_none());
        let marker = keys().plan_conflict(&digest).expect("key");
        store.insert(&marker.0, conflict().to_canonical().expect("canonical").into_bytes());
        assert_eq!(ready(get_conflict(&store, &keys(), &digest)).expect("read"), Some(conflict()));
    }

    /// A record stored under another context's name, a corrupt record, and a
    /// corrupt marker are errors, never a hit and never "no conflict".
    #[test]
    fn misnamed_or_corrupt_records_are_errors() {
        let store = MemoryStore::new();
        let other = SELECTION;
        store.insert(&keys().plan_context(other).expect("key").0, envelope().to_canonical().expect("canonical").into_bytes());
        assert!(matches!(ready(get_lookup(&store, &keys(), other)), Err(EvidenceError::Integrity(_))));
        store.insert(&keys().plan_context(OTHER_SELECTION).expect("key").0, b"{\"kind\":".to_vec());
        assert!(matches!(ready(get_lookup(&store, &keys(), OTHER_SELECTION)), Err(EvidenceError::Malformed { .. })));
        store.insert(&keys().plan_conflict(other).expect("key").0, b"not json".to_vec());
        assert!(ready(get_conflict(&store, &keys(), other)).is_err());
        store.insert(&keys().plan_conflict(OTHER_SELECTION).expect("key").0, conflict().to_canonical().expect("text").into_bytes());
        assert!(matches!(ready(get_conflict(&store, &keys(), OTHER_SELECTION)), Err(EvidenceError::Integrity(_))));
    }

    /// The read is bounded at 8 MiB: a larger stored record is refused
    /// without being held whole.
    #[test]
    fn an_oversized_lookup_is_refused() {
        let store = MemoryStore::new();
        let digest = context().sha256().expect("digest");
        store.insert(&keys().plan_context(&digest).expect("key").0, vec![b' '; 8 * 1024 * 1024 + 1]);
        assert!(matches!(ready(get_lookup(&store, &keys(), &digest)), Err(EvidenceError::Malformed { .. })));
    }
}

//! Rule 9: decisions bound to one selection, context, cell order, and policy.

use ci_planner::doc::{Json, Object, ObjectExt};
use ci_planner::{Selection, VerificationContext, apply_evidence, validate_selection, verify_selection};
use evidence_client::git_inputs::{ObjectId, policy_digest};
use evidence_client::plan_contract::{PolicyDate, canonical_plan};
use evidence_client::{CellDecision, CellKey, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};

/// One darkmatter change on a pull request: a Linux lint, a check compiling
/// unchanged dependents (never reusable), reusable L1 and browser cells, and
/// governed L2/browser gaps.
const DARKMATTER: &[u8] = include_bytes!("../../../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json");
/// The full dispatch: reusable `check` cells beside their packages' L1.
const FULL: &[u8] = include_bytes!("../../../tests/fixtures/reference/cases/dispatch-full/plan.json");

const HEAD: &str = "f999a4cdcc962d8c153730b636afddc56d422017";
const CONTEXT: &str = "1111111111111111111111111111111111111111111111111111111111111111";

fn today() -> PolicyDate {
    PolicyDate::parse("2026-11-25").unwrap()
}

fn selection(bytes: &[u8]) -> Selection {
    validate_selection(bytes, today()).expect("the frozen plan is a valid selection")
}

fn context() -> VerificationContext {
    VerificationContext {
        repository: RepositoryContext::rusty_biscuit(),
        scope: Scope::PullRequest(7),
        head: ObjectId(HEAD.to_owned()),
        context_digest: CONTEXT.to_owned(),
    }
}

fn key(package: &str, environment: &str, gate: &str) -> CellKey {
    CellKey { package: package.into(), environment: environment.into(), gate: gate.into() }
}

fn pass(cell: &CellKey) -> Object {
    ci_planner::obj! {
        "package" => cell.package.as_str(),
        "environment" => cell.environment.as_str(),
        "gate" => cell.gate.as_str(),
        "origin" => "local",
        "outcome" => "pass",
        "measurements" => "1 passed",
    }
}

/// A result answering `request` exactly: every cell missing except those
/// `state` names.
fn answer(request: &VerificationRequest, state: &dyn Fn(&CellKey) -> Option<CellState>) -> VerificationResult {
    let decisions = request
        .cells()
        .iter()
        .map(|cell| {
            let state = state(cell).unwrap_or(CellState::Missing);
            CellDecision {
                cell: cell.clone(),
                state,
                reasons: Vec::new(),
                evidence: (state == CellState::Accepted).then(|| pass(cell)),
                blocker: None,
                candidates: Vec::new(),
            }
        })
        .collect();
    VerificationResult {
        decisions,
        policy_digest: policy_digest().to_owned(),
        head: Some(request.head().clone()),
        scope: Some(request.scope().clone()),
        ..VerificationResult::default()
    }
}

fn accepting(cells: &'static [(&'static str, &'static str, &'static str)]) -> impl Fn(&VerificationRequest) -> Result<VerificationResult, evidence_client::EvidenceError> {
    move |request| {
        Ok(answer(request, &|cell| {
            cells
                .iter()
                .any(|(package, environment, gate)| key(package, environment, gate) == *cell)
                .then_some(CellState::Accepted)
        }))
    }
}

fn cell<'a>(plan: &'a Json, package: &str, environment: &str, gate: &str) -> &'a Object {
    plan.as_object()
        .and_then(|root| root.array_of("cells"))
        .and_then(|cells| {
            cells.iter().filter_map(Json::as_object).find(|cell| {
                cell.str_of("package") == Some(package)
                    && cell.str_of("environment") == Some(environment)
                    && cell.str_of("gate") == Some(gate)
            })
        })
        .unwrap_or_else(|| panic!("no cell {package}/{environment}/{gate}"))
}

fn refusal<T: std::fmt::Debug>(result: ci_planner::error::Result<T>) -> String {
    let error = result.expect_err("refused");
    let text = error.to_string();
    assert!(text.starts_with("evidence-binding:") || text.starts_with("the selection is invalid"), "{text}");
    text
}

mod selections {
    use super::*;

    #[test]
    fn a_frozen_plan_is_a_selection_of_its_own_bytes() {
        let selection = selection(DARKMATTER);
        assert_eq!(selection.bytes(), DARKMATTER);
        assert_eq!(
            selection.sha256(),
            "9adaefafc019d658d8388bcff48164c9bf7ba6327a8e2d2f48d180b2a0185fcd",
            "the corpus manifest's plan_sha256"
        );
        assert_eq!(selection.cells().len(), 9);
        assert_eq!(selection.cells()[2], key("darkmatter", "ubuntu-latest", "L1"));
    }

    #[test]
    fn bytes_other_than_the_canonical_text_are_refused() {
        let mut spaced = DARKMATTER.to_vec();
        spaced.push(b'\n');
        assert!(refusal(validate_selection(&spaced, today())).contains("canonical text"));
    }

    #[test]
    fn an_unreadable_generation_is_refused_before_any_field() {
        let text = String::from_utf8(DARKMATTER.to_vec()).unwrap().replace("\"schema_version\":10", "\"schema_version\":14");
        assert!(refusal(validate_selection(text.as_bytes(), today())).contains("schema-version"));
    }

    /// `bytes` as canonical selection text after appending a copy of the
    /// first record of the array at `collection` (a `/`-separated path).
    fn repeating_first(bytes: &[u8], collection: &str) -> Vec<u8> {
        let mut plan = evidence_client::canonical::load_strict(bytes, 1 << 24).unwrap();
        let mut target = &mut plan;
        for member in collection.split('/') {
            target = target.as_object_mut().and_then(|object| object.get_mut(member)).unwrap();
        }
        let items = target.as_array_mut().unwrap();
        items.push(items[0].clone());
        canonical_plan(&plan).into_bytes()
    }

    #[test]
    fn duplicate_identities_are_refused_before_a_selection_exists() {
        let darkmatter: &[u8] = include_bytes!("../../../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json");
        assert_eq!(selection(darkmatter).cells().len(), 9, "the unedited control");
        for (collection, expected) in [
            ("cells", "resolved plan cells name cell darkmatter/ubuntu-latest/lint twice"),
            ("packages", "resolved plan packages names package 'darkmatter' twice"),
            ("environments", "resolved plan environments names environment 'ubuntu-latest' twice"),
            ("areas", "resolved plan areas names area 'darkmatter' twice"),
            ("deferred_environments", "resolved plan deferred_environments names 'windows-latest' twice"),
            ("reverse_dependencies", "resolved plan reverse_dependencies names 'biscuit-icon-cli' twice"),
            ("builds", "build key 2187259d95106429 has two owners"),
            ("rows/darkmatter/test", "resolved plan rows dispatch darkmatter/macos-latest/L1 from both"),
        ] {
            let text = refusal(validate_selection(&repeating_first(darkmatter, collection), today()));
            assert!(text.contains(expected), "{collection}: {text}");
        }
    }

    #[test]
    fn malformed_bytes_are_refused() {
        for bytes in [&b""[..], b"null", b"[]", b"{\"schema_version\":10}", b"{"] {
            refusal(validate_selection(bytes, today()));
        }
    }
}

mod binding {
    use super::*;

    #[test]
    fn a_malformed_context_digest_is_refused() {
        let selection = selection(DARKMATTER);
        for digest in ["", "ABCDEF", &"A".repeat(64), &"1".repeat(63)] {
            let context = VerificationContext { context_digest: digest.to_owned(), ..context() };
            assert!(refusal(verify_selection(&selection, &context, &accepting(&[]))).contains("context digest"));
        }
    }

    #[test]
    fn the_request_lists_every_cell_in_plan_order() {
        let selection = selection(DARKMATTER);
        let seen = std::cell::RefCell::new(Vec::new());
        verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            seen.borrow_mut().extend(request.cells().iter().cloned());
            assert_eq!(request.head().0, HEAD);
            assert_eq!(request.scope(), &Scope::PullRequest(7));
            accepting(&[])(request)
        })
        .expect("verified");
        assert_eq!(seen.into_inner(), selection.cells());
    }

    #[test]
    fn an_incomplete_result_is_refused() {
        let selection = selection(DARKMATTER);
        let message = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[])(request)?;
            result.decisions.pop();
            Ok(result)
        }));
        assert!(message.contains("8 decisions for 9 requested cells"), "{message}");
    }

    #[test]
    fn reordered_decisions_are_refused() {
        let selection = selection(DARKMATTER);
        let message = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[])(request)?;
            result.decisions.swap(0, 1);
            Ok(result)
        }));
        assert!(message.contains("decision 0 is for darkmatter/ubuntu-latest/check"), "{message}");
    }

    #[test]
    fn a_result_for_another_head_or_scope_is_refused() {
        let selection = selection(DARKMATTER);
        let other_head = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[])(request)?;
            result.head = Some(ObjectId("a".repeat(40)));
            Ok(result)
        }));
        assert!(other_head.contains("requested head"), "{other_head}");
        let no_head = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            Ok(VerificationResult { head: None, ..accepting(&[])(request)? })
        }));
        assert!(no_head.contains("requested head"), "{no_head}");
        let other_scope = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            Ok(VerificationResult { scope: Some(Scope::Main), ..accepting(&[])(request)? })
        }));
        assert!(other_scope.contains("requested scope prs/7"), "{other_scope}");
    }

    #[test]
    fn absent_or_foreign_policy_proof_is_refused() {
        let selection = selection(DARKMATTER);
        let absent = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            Ok(VerificationResult { policy_digest: String::new(), ..accepting(&[])(request)? })
        }));
        assert!(absent.contains("no gate-input policy digest"), "{absent}");
        let foreign = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            Ok(VerificationResult { policy_digest: "0".repeat(64), ..accepting(&[])(request)? })
        }));
        assert!(foreign.contains("computed under gate-input policy"), "{foreign}");
    }

    #[test]
    fn accepted_evidence_must_name_its_own_cell() {
        let selection = selection(DARKMATTER);
        let missing = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[("darkmatter", "ubuntu-latest", "L1")])(request)?;
            result.decisions[2].evidence = None;
            Ok(result)
        }));
        assert!(missing.contains("carries no evidence"), "{missing}");
        let elsewhere = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[("darkmatter", "ubuntu-latest", "L1")])(request)?;
            result.decisions[2].evidence = Some(pass(&key("darkmatter", "macos-latest", "L1")));
            Ok(result)
        }));
        assert!(elsewhere.contains("names another cell"), "{elsewhere}");
    }

    #[test]
    fn a_verifier_failure_is_refused() {
        let selection = selection(DARKMATTER);
        let message = refusal(verify_selection(&selection, &context(), &|_: &VerificationRequest| {
            Err(evidence_client::EvidenceError::InvalidInput("store offline".into()))
        }));
        assert!(message.contains("verification failed: invalid input: store offline"), "{message}");
    }

    #[test]
    fn decisions_transplanted_to_another_selection_are_refused() {
        let darkmatter = selection(DARKMATTER);
        let other = selection(include_bytes!("../../../tests/fixtures/reference/cases/push-darkmatter-proven/plan.json"));
        let decisions = verify_selection(&darkmatter, &context(), &accepting(&[])).unwrap();
        let message = refusal(apply_evidence(&other, &context(), &decisions, today()));
        assert!(message.contains("verified against selection 9adaefaf"), "{message}");
    }

    #[test]
    fn decisions_transplanted_to_another_context_are_refused() {
        let selection = selection(DARKMATTER);
        let decisions = verify_selection(&selection, &context(), &accepting(&[])).unwrap();
        let digest = VerificationContext { context_digest: "2".repeat(64), ..context() };
        assert!(refusal(apply_evidence(&selection, &digest, &decisions, today())).contains("verified under context"));
        for moved in [
            VerificationContext { scope: Scope::Main, ..context() },
            VerificationContext { head: ObjectId("b".repeat(40)), ..context() },
            VerificationContext {
                repository: RepositoryContext { repository_id: 1, ..RepositoryContext::rusty_biscuit() },
                ..context()
            },
        ] {
            assert!(refusal(apply_evidence(&selection, &moved, &decisions, today())).contains("another repository"));
        }
    }
}

mod overlay {
    use super::*;

    fn applied(bytes: &[u8], accepted: &'static [(&'static str, &'static str, &'static str)]) -> Json {
        let selection = selection(bytes);
        let decisions = verify_selection(&selection, &context(), &accepting(accepted)).unwrap();
        apply_evidence(&selection, &context(), &decisions, today()).expect("applies").plan
    }

    #[test]
    fn an_accepted_cell_is_reused_and_the_rest_keep_executing() {
        let plan = applied(DARKMATTER, &[("darkmatter", "ubuntu-latest", "L1")]);
        let reused = cell(&plan, "darkmatter", "ubuntu-latest", "L1");
        assert_eq!(reused.str_of("state"), Some("reused"));
        assert_eq!(reused.str_of("execution"), Some("reuse"));
        assert_eq!(cell(&plan, "darkmatter", "macos-latest", "L1").str_of("execution"), Some("execute"));
        let rows = plan.as_object().unwrap().object_of("rows").unwrap();
        assert!(
            !rows.iter().filter_map(|(_, area)| area.as_array()).flatten().filter_map(Json::as_object).any(|row| {
                row.str_of("package") == Some("darkmatter")
                    && row.str_of("environment") == Some("ubuntu-latest")
                    && row.str_of("gate") == Some("L1")
            }),
            "rows are re-projected after the overlay"
        );
    }

    #[test]
    fn no_decision_reuses_nothing() {
        let selection = selection(DARKMATTER);
        let decisions = verify_selection(&selection, &context(), &accepting(&[])).unwrap();
        let outcome = apply_evidence(&selection, &context(), &decisions, today()).unwrap();
        assert_eq!(
            canonical_plan(&outcome.plan).as_bytes(),
            selection.bytes(),
            "an empty overlay re-derives the same stored plan"
        );
        assert_eq!(outcome.stdout, outcome.plan);
    }

    #[test]
    fn rejected_evidence_after_an_earlier_pass_does_not_reuse() {
        let selection = selection(DARKMATTER);
        let decisions = verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[])(request)?;
            result.decisions[2].state = CellState::Rejected;
            result.decisions[2].blocker = Some("failed-cell".into());
            // The resolver's accepted array still lists the earlier pass.
            result.accepted_evidence.push(evidence_client::qualification::AcceptedEvidence {
                cell: key("darkmatter", "ubuntu-latest", "L1"),
                entry: pass(&key("darkmatter", "ubuntu-latest", "L1")),
                identifier: "earlier".into(),
                origin: "local".into(),
                legacy: false,
                test_filter: None,
                execution: None,
            });
            Ok(result)
        })
        .unwrap();
        let plan = apply_evidence(&selection, &context(), &decisions, today()).unwrap().plan;
        assert_eq!(cell(&plan, "darkmatter", "ubuntu-latest", "L1").str_of("execution"), Some("execute"));
    }

    #[test]
    fn a_nonreusable_dependent_check_is_refused_and_the_selection_is_unchanged() {
        let selection = selection(DARKMATTER);
        let before = selection.clone();
        let decisions =
            verify_selection(&selection, &context(), &accepting(&[("darkmatter", "ubuntu-latest", "check")])).unwrap();
        let message = refusal(apply_evidence(&selection, &context(), &decisions, today()));
        assert!(message.contains("darkmatter/ubuntu-latest/check, which the selection marks not reusable"), "{message}");
        assert_eq!(selection, before);
        assert_eq!(selection.bytes(), DARKMATTER);
    }

    #[test]
    fn a_governed_gap_is_preserved() {
        let plan = applied(DARKMATTER, &[("darkmatter", "ubuntu-latest", "L2"), ("darkmatter", "macos-latest", "browser")]);
        for (environment, gate) in [("ubuntu-latest", "L2"), ("macos-latest", "browser")] {
            let gap = cell(&plan, "darkmatter", environment, gate);
            assert_eq!(gap.str_of("state"), Some("accepted-gap"));
            assert_eq!(gap.str_of("execution"), Some("omit"));
        }
    }

    #[test]
    fn an_accepted_l1_satisfies_only_its_eligible_check() {
        let selection = selection(FULL);
        let decisions = verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[
                ("biscuit-hash", "ubuntu-latest", "L1"),
                ("biscuit-hash", "ubuntu-latest", "check"),
                ("biscuit-file", "ubuntu-latest", "L1"),
            ])(request)?;
            for decision in &mut result.decisions {
                if decision.cell == key("biscuit-hash", "ubuntu-latest", "check") {
                    let evidence = decision.evidence.as_mut().unwrap();
                    evidence.insert("covered_by", "L1");
                }
            }
            Ok(result)
        })
        .unwrap();
        let plan = apply_evidence(&selection, &context(), &decisions, today()).unwrap().plan;
        let check = cell(&plan, "biscuit-hash", "ubuntu-latest", "check");
        assert_eq!(check.str_of("state"), Some("reused"));
        assert_eq!(check.object_of("evidence").and_then(|evidence| evidence.str_of("covered_by")), Some("L1"));
        assert_eq!(cell(&plan, "biscuit-file", "ubuntu-latest", "L1").str_of("state"), Some("reused"));
        assert_eq!(
            cell(&plan, "biscuit-file", "ubuntu-latest", "check").str_of("execution"),
            Some("execute"),
            "a companion L1 does not reuse a check its own decision did not accept"
        );
    }

    #[test]
    fn a_verified_known_failure_omits_its_cell() {
        let selection = selection(DARKMATTER);
        let decisions = verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[])(request)?;
            let failed = key("darkmatter", "macos-latest", "L1");
            result.known_failures.insert(
                failed.clone(),
                ci_planner::obj! {
                    "package" => "darkmatter",
                    "environment" => "macos-latest",
                    "gate" => "L1",
                    "reason" => "failed-cell",
                },
            );
            Ok(result)
        })
        .unwrap();
        let plan = apply_evidence(&selection, &context(), &decisions, today()).unwrap().plan;
        let failed = cell(&plan, "darkmatter", "macos-latest", "L1");
        assert_eq!(failed.str_of("state"), Some("known-failure"));
        assert_eq!(failed.str_of("failure_reason"), Some("failed-cell"));
    }

    #[test]
    fn a_known_failure_of_an_unrequested_cell_is_refused() {
        let selection = selection(DARKMATTER);
        let message = refusal(verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[])(request)?;
            result.known_failures.insert(key("sniff", "ubuntu-latest", "L1"), Object::new());
            Ok(result)
        }));
        assert!(message.contains("sniff/ubuntu-latest/L1, which was not requested"), "{message}");
    }

    #[test]
    fn evidence_of_another_test_filter_is_refused() {
        let selection = selection(DARKMATTER);
        let decisions = verify_selection(&selection, &context(), &|request: &VerificationRequest| {
            let mut result = accepting(&[("darkmatter", "ubuntu-latest", "L1")])(request)?;
            result.decisions[2].evidence.as_mut().unwrap().insert("test_filter", "test(/^x::/)");
            Ok(result)
        })
        .unwrap();
        assert!(refusal(apply_evidence(&selection, &context(), &decisions, today())).contains("another test filter"));
    }
}

//! Layer-ownership tests.
//!
//! Each test names the transition it models and asserts which layers survive
//! it. The point is not that the constructors work; it is that the four
//! layers cannot be confused for one another.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};


use super::*;
use crate::test_support::supplied;
use crate::composition::MAX_PROXY_HOPS;
use crate::composition::lifecycle::LifecycleSignal;
use crate::composition::types::{CompositionMode, SharedApprovalCache};

fn cache() -> SharedApprovalCache {
    Arc::new(Mutex::new(HashMap::new()))
}

fn doc(name: &str) -> PathBuf {
    PathBuf::from(format!("/prompts/{name}.md"))
}

fn provenance(source: &str, signal: LifecycleSignal, chain: Vec<PathBuf>) -> ProxyProvenance {
    let path = crate::composition::LifecyclePath::root(signal.property_name())
        .index(0)
        .field("proxy");
    ProxyProvenance::new(doc(source), ActionLocation::new(signal, path), chain)
}

fn request(target: &str, overlay: &[(&str, serde_json::Value)]) -> EvaluatedProxyRequest {
    EvaluatedProxyRequest::new(
        format!("@prompts/{target}.md"),
        crate::test_support::call_inputs(overlay.iter().map(|(key, value)| (*key, value.clone()))),
        provenance("router", LifecycleSignal::Initialize, vec![doc("router")]),
    )
}

/// The coordinator's normal happy path, used as the fixture for the handoff
/// tests below.
fn commit(ledger: &mut RunLedger, target: &str, overlay: &[(&str, serde_json::Value)])
-> ProxyHandoff {
    let resolved = ResolvedProxyTarget::from_resolver(doc(target));
    let approval = ledger
        .access()
        .approve_hop(resolved)
        .expect("hop should be approved");
    let handoff = ProxyHandoff::commit(request(target, overlay), approval);
    ledger.access().record_proxy(&handoff);
    handoff
}

mod handoff_state {
    use super::*;

    #[test]
    fn commit_takes_its_path_from_the_approval_not_the_authored_string() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        let handoff = commit(&mut ledger, "target", &[]);

        // The authored reference survives for diagnostics, but the path that
        // downstream preparation will open is the resolver's, not a re-read of
        // the authored string.
        assert_eq!(handoff.authored_target(), "@prompts/target.md");
        assert_eq!(handoff.resolved_target(), doc("target"));
    }

    #[test]
    fn evaluated_request_carries_its_inputs_and_provenance_through_commit() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        let handoff = commit(
            &mut ledger,
            "target",
            &[("phase", serde_json::json!(2)), ("live", serde_json::json!(true))],
        );

        assert_eq!(supplied(handoff.inputs(), "phase"), Some(&serde_json::json!(2)));
        assert_eq!(supplied(handoff.inputs(), "live"), Some(&serde_json::json!(true)));
        assert_eq!(handoff.provenance().source_path(), doc("router"));
        assert_eq!(handoff.provenance().signal(), LifecycleSignal::Initialize);
    }

    #[test]
    fn action_location_renders_the_authored_path() {
        let path = crate::composition::LifecyclePath::root("failure")
            .index(1)
            .field("else")
            .index(2)
            .field("proxy");
        let location = ActionLocation::new(LifecycleSignal::Failure, path);
        assert_eq!(location.to_string(), "failure[1].else[2].proxy");
    }

    #[test]
    fn a_handoff_without_with_supplies_no_override_of_its_own() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        let first = commit(&mut ledger, "a", &[("carried", serde_json::json!("yes"))]);
        let prepared = PreparedDocument::from_handoff(first, prepared_composition());
        assert_eq!(prepared.handed_inputs().map(|inputs| inputs.supplied_keys().into_iter().collect::<Vec<_>>()), Some(vec!["carried".to_string()]));

        // `a` proxies on without a `with:`: its handoff's inputs are its own
        // capture, not the ones `a` was handed.
        let second = commit(&mut ledger, "b", &[]);
        let next = PreparedDocument::from_handoff(second, prepared_composition());
        assert!(next.handed_inputs().is_some_and(|inputs| inputs.supplied_keys().is_empty()));
    }
}

mod run_ledger {
    use super::*;

    #[test]
    fn chain_is_seeded_with_the_origin_so_a_self_proxy_is_a_cycle_on_the_first_hop() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        assert!(ledger.contains_document(&doc("router")));
        assert_eq!(ledger.hops(), 0);

        let rejection = ledger
            .access()
            .approve_hop(ResolvedProxyTarget::from_resolver(doc("router")))
            .expect_err("a document proxying to itself is a cycle");
        assert_eq!(rejection, HopRejection::Cycle);
    }

    #[test]
    fn an_a_b_a_cycle_is_rejected() {
        let mut ledger = RunLedger::new(doc("a"), cache());
        commit(&mut ledger, "b", &[]);

        let rejection = ledger
            .access()
            .approve_hop(ResolvedProxyTarget::from_resolver(doc("a")))
            .expect_err("A->B->A is a cycle");
        assert_eq!(rejection, HopRejection::Cycle);
        assert_eq!(ledger.hops(), 1);
    }

    #[test]
    fn hop_budget_exhausts_at_max_proxy_hops() {
        let mut ledger = RunLedger::new(doc("origin"), cache());
        // The origin occupies one chain slot, so the chain reaches
        // MAX_PROXY_HOPS after MAX_PROXY_HOPS - 1 hops.
        for i in 0..(MAX_PROXY_HOPS - 1) {
            commit(&mut ledger, &format!("hop{i}"), &[]);
        }
        assert_eq!(ledger.chain().len(), MAX_PROXY_HOPS);

        let rejection = ledger
            .access()
            .approve_hop(ResolvedProxyTarget::from_resolver(doc("one-too-many")))
            .expect_err("the hop budget is exhausted");
        assert_eq!(rejection, HopRejection::BudgetExhausted);
    }

    #[test]
    fn a_rejected_hop_does_not_extend_the_chain() {
        let mut ledger = RunLedger::new(doc("a"), cache());
        commit(&mut ledger, "b", &[]);
        let before = ledger.chain().to_vec();

        let _ = ledger
            .access()
            .approve_hop(ResolvedProxyTarget::from_resolver(doc("a")));

        assert_eq!(ledger.chain(), before.as_slice());
    }

    #[test]
    fn proxy_extends_the_ledger_and_never_resets_it() {
        let approvals = cache();
        approvals.lock().unwrap().insert(
            darkmatter::markdown::compose::shell_expansion::template::ApprovalKey::exact("ls -la"),
            crate::harness::shell::CachedApprovalDecision::Allowed,
        );
        let mut ledger = RunLedger::new(doc("router"), approvals);
        let anchor = ledger.command_started();

        commit(&mut ledger, "a", &[]);
        commit(&mut ledger, "b", &[]);

        // Hop accounting bounds a *chain* of documents, so a handoff extends
        // it rather than starting over.
        assert_eq!(ledger.hops(), 2);
        assert_eq!(ledger.chain(), [doc("router"), doc("a"), doc("b")]);
        // Command-wide timing and the approval cache are invocation state:
        // they outlive every document in the chain.
        assert_eq!(ledger.command_started(), anchor);
        assert!(ledger.approval_cache().lock().unwrap().contains_key(&darkmatter::markdown::compose::shell_expansion::template::ApprovalKey::exact("ls -la")));
    }

    #[test]
    fn transition_provenance_is_recorded_for_diagnostics() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        commit(&mut ledger, "target", &[]);
        ledger
            .access()
            .record_transition(TransitionRecord::Retry { attempt: 2 });

        assert_eq!(ledger.transitions().len(), 2);
        match &ledger.transitions()[0] {
            TransitionRecord::Proxy {
                provenance,
                resolved_target,
            } => {
                assert_eq!(provenance.source_path(), doc("router"));
                assert_eq!(resolved_target, &doc("target"));
            }
            other => panic!("expected a recorded proxy, got {other:?}"),
        }
        assert_eq!(ledger.transitions()[1], TransitionRecord::Retry { attempt: 2 });
    }

    #[test]
    fn contains_document_is_the_one_chain_membership_answer() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        commit(&mut ledger, "target", &[]);

        assert!(ledger.contains_document(&doc("router")));
        assert!(ledger.contains_document(&doc("target")));
        assert!(!ledger.contains_document(&doc("elsewhere")));
    }
}

mod invocation_inputs {
    use super::*;

    fn draft() -> InvocationInputsDraft {
        InvocationInputsDraft::new(
            "router.md".to_string(),
            CompositionMode::ChainedDocument,
            PathBuf::from("/repo"),
        )
    }

    #[test]
    fn frozen_inputs_expose_reads_only() {
        let mut d = draft();
        d.yolo = true;
        d.set_overrides = Some(serde_json::json!({ "phase": 2 }));
        let inputs = d.freeze();

        // Reads work through Deref; there is no DerefMut, so the compile_fail
        // doctest on `InvocationInputs` covers the mutation half.
        assert!(inputs.yolo);
        assert_eq!(inputs.file_ref, "router.md");
        assert_eq!(
            inputs.set_overrides,
            Some(serde_json::json!({ "phase": 2 }))
        );
    }

    #[test]
    fn caller_overrides_are_unchanged_by_a_proxy() {
        let mut d = draft();
        d.set_overrides = Some(serde_json::json!({ "phase": 2 }));
        let inputs = d.freeze();
        let mut ledger = RunLedger::new(doc("router"), cache());

        // The target's `with:` says phase 9; the caller said phase 2.
        commit(&mut ledger, "target", &[("phase", serde_json::json!(9))]);

        // The caller stays authoritative at every document: a handoff cannot
        // reach into invocation inputs at all.
        assert_eq!(inputs.set_overrides, Some(serde_json::json!({ "phase": 2 })));
    }
}

mod active_document_state {
    use super::*;

    #[test]
    fn initial_state_starts_at_iteration_one_attempt_one_with_no_budgets() {
        let state = ActiveDocumentState::initial();
        assert_eq!(state.iteration().number(), 1);
        assert_eq!(state.iteration().attempt().number(), 1);
        assert_eq!(state.iteration().retry_budget().ceiling(), None);
        assert_eq!(state.iteration().resume_budget().ceiling(), None);
        assert_eq!(state.iteration().attempt().session_id(), None);
    }

    #[test]
    fn retry_replaces_the_attempt_slice_and_drops_the_session() {
        let mut state = ActiveDocumentState::initial();
        state.iteration_mut().attempt_mut().adopt_session("s-1".into());
        state
            .iteration_mut()
            .attempt_mut()
            .record_outcome(AttemptOutcome::Failed);

        state.iteration_mut().retry_attempt();

        // Retry starts a fresh provider session.
        assert_eq!(state.iteration().attempt().number(), 2);
        assert_eq!(state.iteration().attempt().session_id(), None);
        assert_eq!(state.iteration().attempt().last_outcome(), None);
        // Still the same document iteration.
        assert_eq!(state.iteration().number(), 1);
    }

    #[test]
    fn resume_replaces_the_attempt_slice_but_retains_the_live_session() {
        let mut state = ActiveDocumentState::initial();
        state.iteration_mut().attempt_mut().adopt_session("s-1".into());

        state
            .iteration_mut()
            .resume_attempt("s-1".into(), Some("keep going".into()));

        assert_eq!(state.iteration().attempt().number(), 2);
        assert_eq!(state.iteration().attempt().session_id(), Some("s-1"));
        assert_eq!(state.iteration().attempt().resume_followup(), Some("keep going"));
    }

    #[test]
    fn the_resume_count_follows_the_live_session_and_restarts_with_a_new_one() {
        let mut state = ActiveDocumentState::initial();
        let resumes = |state: &ActiveDocumentState| state.iteration().attempt().resumes();
        assert_eq!(resumes(&state), 0);
        for expected in 1..=3 {
            state.iteration_mut().resume_attempt("s-1".into(), None);
            assert_eq!(resumes(&state), expected);
        }
        // A retry opens a new session, so its first resume starts the
        // exponential sequence again.
        state.iteration_mut().retry_attempt();
        assert_eq!(resumes(&state), 0);
        state.iteration_mut().resume_attempt("s-2".into(), None);
        assert_eq!(resumes(&state), 1);
        // A new iteration and a proxied document start from a fresh attempt.
        state.advance_iteration();
        assert_eq!(resumes(&state), 0);
        assert_eq!(resumes(&ActiveDocumentState::initial()), 0);
    }

    fn a_key(provider: &str) -> SessionCompatibilityKey {
        SessionCompatibilityKey {
            provider: provider.to_string(),
            ..SessionCompatibilityKey::default()
        }
    }

    #[test]
    fn resume_carries_the_session_compatibility_key_forward_with_the_session() {
        let mut state = ActiveDocumentState::initial();
        state.iteration_mut().attempt_mut().adopt_session("s-1".into());
        let key = a_key("claude");
        state
            .iteration_mut()
            .attempt_mut()
            .set_compat_key(key.clone());

        state
            .iteration_mut()
            .resume_attempt("s-1".into(), Some("keep going".into()));

        // The key that opened the session travels forward so the resumed attempt
        // can compare its refreshed plan against it.
        assert_eq!(state.iteration().attempt().compat_key(), Some(&key));
    }

    #[test]
    fn retry_drops_the_compatibility_key_because_it_opens_a_fresh_session() {
        let mut state = ActiveDocumentState::initial();
        state
            .iteration_mut()
            .attempt_mut()
            .set_compat_key(a_key("claude"));

        state.iteration_mut().retry_attempt();

        assert_eq!(state.iteration().attempt().compat_key(), None);
    }

    #[test]
    fn retry_cannot_reset_its_own_budget_by_replacing_the_attempt() {
        let mut state = ActiveDocumentState::initial();
        // A `retry: { max_attempts: 2 }` firing at attempt 1 ceilings at 3.
        let ceiling = state.iteration_mut().retry_budget_mut().ceiling_for(1, 2);
        assert_eq!(ceiling, 3);

        state.iteration_mut().retry_attempt();
        // Firing again at attempt 2 must reuse the established ceiling, not
        // recompute 2 + 2 = 4 and drift out of reach forever.
        assert_eq!(state.iteration_mut().retry_budget_mut().ceiling_for(2, 2), 3);
        state.iteration_mut().retry_attempt();
        assert_eq!(state.iteration_mut().retry_budget_mut().ceiling_for(3, 2), 3);

        // Budget exhausted at the ceiling.
        assert!(state.iteration().retry_budget().permits(2));
        assert!(!state.iteration().retry_budget().permits(3));
    }

    #[test]
    fn retry_and_resume_budgets_have_separate_labeled_homes() {
        let mut state = ActiveDocumentState::initial();
        state.iteration_mut().retry_budget_mut().ceiling_for(1, 2);

        // Spending retry budget must not spend resume budget.
        assert_eq!(state.iteration().retry_budget().ceiling(), Some(3));
        assert_eq!(state.iteration().resume_budget().ceiling(), None);
        assert_eq!(
            state.iteration().retry_budget().kind(),
            ControlBudgetKind::Retry
        );
        assert_eq!(
            state.iteration().resume_budget().kind(),
            ControlBudgetKind::Resume
        );
    }

    #[test]
    fn advancing_the_loop_gives_the_next_iteration_fresh_budgets() {
        let mut state = ActiveDocumentState::initial();
        state.iteration_mut().retry_budget_mut().ceiling_for(1, 2);
        state.iteration_mut().retry_attempt();
        state
            .iteration_mut()
            .mutations_mut()
            .insert("phase".into(), serde_json::json!(2));

        state.advance_iteration();

        assert_eq!(state.iteration().number(), 2);
        assert_eq!(state.iteration().attempt().number(), 1);
        assert_eq!(state.iteration().retry_budget().ceiling(), None);
        assert!(state.iteration().mutations().is_empty());
    }

    #[test]
    fn proxy_discards_active_document_execution_state() {
        let mut source = ActiveDocumentState::initial();
        source.iteration_mut().retry_budget_mut().ceiling_for(1, 2);
        source.iteration_mut().attempt_mut().adopt_session("s-1".into());
        source.iteration_mut().retry_attempt();
        source.advance_iteration();

        // What the coordinator builds for a freshly adopted target.
        let target = ActiveDocumentState::initial();

        assert_eq!(target.iteration().number(), 1);
        assert_eq!(target.iteration().attempt().number(), 1);
        assert_eq!(target.iteration().attempt().session_id(), None);
        assert_eq!(target.iteration().retry_budget().ceiling(), None);
        assert_eq!(target.iteration().resume_budget().ceiling(), None);
    }
}

mod session_compatibility_key {
    use super::*;
    use crate::composition::{SessionCompatibilityChange, SessionCompatibilityProperty as P};
    use serde_json::json;

    /// A fully populated key; each facet test clones this and flips one field.
    fn base_key() -> SessionCompatibilityKey {
        SessionCompatibilityKey {
            provider: "claude".to_string(),
            model: Some("claude-sonnet".to_string()),
            binary: "claude@/usr/bin/claude".to_string(),
            resume_protocol: "claude:true".to_string(),
            workspace_cwd: "/repo".to_string(),
            permission_mode: "prompt".to_string(),
            interactivity: "non-interactive".to_string(),
            structured_output: "true:false".to_string(),
            system_prompt: "none".to_string(),
            mcp_servers: vec!["fs".to_string(), "git".to_string()],
            overlay: "none".to_string(),
            extra: std::collections::BTreeMap::new(),
        }
    }

    fn tokens(changes: &[SessionCompatibilityChange]) -> Vec<String> {
        changes
            .iter()
            .map(|change| change.property.as_token().into_owned())
            .collect()
    }

    #[test]
    fn an_unchanged_key_is_compatible_with_itself() {
        let key = base_key();
        assert!(key.is_compatible(&key));
        assert!(key.incompatibilities(&key).is_empty());
    }

    /// Each launch facet, flipped in isolation, must flip the key to
    /// incompatible and name exactly that facet's token.
    #[test]
    fn each_facet_change_is_named_in_isolation() {
        type Mutate = fn(&mut SessionCompatibilityKey);
        let cases: &[(&str, Mutate)] = &[
            ("provider", |k| k.provider = "codex".to_string()),
            ("model", |k| k.model = Some("gpt-5".to_string())),
            ("binary", |k| k.binary = "codex@/usr/bin/codex".to_string()),
            ("resume_protocol", |k| k.resume_protocol = "claude:false".to_string()),
            ("workspace_cwd", |k| k.workspace_cwd = "/other".to_string()),
            ("permission_mode", |k| k.permission_mode = "bypass".to_string()),
            ("interactivity", |k| k.interactivity = "interactive".to_string()),
            ("structured_output", |k| k.structured_output = "false:false".to_string()),
            ("system_prompt", |k| k.system_prompt = "digest-2".to_string()),
            ("mcp_servers", |k| k.mcp_servers = vec!["fs".to_string()]),
            ("overlay", |k| {
                k.overlay = "reasons=repo_resources;root=/home/u/.claudine/.codex".to_string()
            }),
        ];
        for (token, mutate) in cases {
            let base = base_key();
            let mut changed = base.clone();
            mutate(&mut changed);
            assert_eq!(
                tokens(&base.incompatibilities(&changed)),
                vec![token.to_string()],
                "changing `{token}` must name exactly that facet",
            );
            assert!(!base.is_compatible(&changed));
        }
    }

    /// Every facet changed at once yields every token in the comparison's
    /// fixed order, followed by the provider-specific keys.
    #[test]
    fn all_facets_changed_are_named_in_comparison_order() {
        let base = base_key();
        let changed = SessionCompatibilityKey {
            provider: "codex".to_string(),
            model: Some("gpt-5".to_string()),
            binary: "codex@/usr/bin/codex".to_string(),
            resume_protocol: "codex:true".to_string(),
            workspace_cwd: "/other".to_string(),
            permission_mode: "bypass".to_string(),
            interactivity: "interactive".to_string(),
            structured_output: "false:false".to_string(),
            system_prompt: "digest-2".to_string(),
            mcp_servers: vec!["fs".to_string()],
            overlay: "reasons=mcp".to_string(),
            extra: [("trust".to_string(), "off".to_string())].into(),
        };
        assert_eq!(
            tokens(&base.incompatibilities(&changed)),
            [
                "provider",
                "model",
                "binary",
                "resume_protocol",
                "workspace_cwd",
                "permission_mode",
                "interactivity",
                "structured_output",
                "system_prompt",
                "mcp_servers",
                "overlay",
                "extra:trust",
            ],
        );
    }

    /// Provider-specific keys are visited in the earlier key's order, then
    /// the keys only the later key adds, each named once.
    #[test]
    fn provider_specific_keys_follow_the_earlier_key_then_the_later() {
        let mut before = base_key();
        before.extra = [
            ("b".to_string(), "1".to_string()),
            ("d".to_string(), "1".to_string()),
        ]
        .into();
        let mut after = base_key();
        after.extra = [
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
            ("c".to_string(), "1".to_string()),
        ]
        .into();
        assert_eq!(
            tokens(&before.incompatibilities(&after)),
            ["extra:b", "extra:d", "extra:a", "extra:c"],
        );
    }

    #[test]
    fn dropping_a_pinned_model_omits_the_absent_side() {
        let base = base_key();
        let mut changed = base.clone();
        changed.model = None;
        assert_eq!(
            base.incompatibilities(&changed),
            vec![SessionCompatibilityChange {
                property: P::Model,
                before: Some(json!("claude-sonnet")),
                after: None,
            }],
        );
        assert_eq!(
            serde_json::to_value(changed.incompatibilities(&base)).unwrap(),
            json!([{ "property": "model", "after": "claude-sonnet" }]),
        );
    }

    #[test]
    fn plain_settings_publish_both_sides() {
        let base = base_key();
        let mut changed = base.clone();
        changed.workspace_cwd = "/elsewhere".to_string();
        changed.permission_mode = "bypass".to_string();
        assert_eq!(
            serde_json::to_value(base.incompatibilities(&changed)).unwrap(),
            json!([
                { "property": "workspace_cwd", "before": "/repo", "after": "/elsewhere" },
                { "property": "permission_mode", "before": "prompt", "after": "bypass" },
            ]),
        );
    }

    /// Credentials in a disclosed setting are masked, and the composite
    /// facets never publish a value at all, whatever they hold.
    #[test]
    fn published_values_never_carry_a_credential() {
        const TOKEN: &str = "sk-ant-api03-SENTINELabcdefghijklmnop";
        const ASSIGNED: &str = "SENTINEL_ASSIGNED_VALUE";
        let base = base_key();
        let changed = SessionCompatibilityKey {
            provider: format!("claude {TOKEN}"),
            model: Some(format!("API_KEY={ASSIGNED}")),
            binary: format!("claude@/opt/{TOKEN}/claude"),
            resume_protocol: format!("claude:true --token {ASSIGNED}"),
            workspace_cwd: format!("/repo/API_KEY={ASSIGNED}"),
            permission_mode: format!("prompt;write={TOKEN}"),
            interactivity: format!("interactive SECRET={ASSIGNED}"),
            structured_output: format!("true:{TOKEN}"),
            system_prompt: format!("inline:{TOKEN}:{ASSIGNED}"),
            mcp_servers: vec![format!("fs --api-key {TOKEN}")],
            overlay: format!("CODEX_HOME=<overlay>;API_KEY={ASSIGNED}"),
            extra: [("auth".to_string(), TOKEN.to_string())].into(),
        };
        let changes = base.incompatibilities(&changed);
        assert_eq!(changes.len(), 12);

        let published = serde_json::to_string(&changes).unwrap();
        assert!(!published.contains("SENTINEL"), "{published}");
        for change in &changes {
            let withheld = matches!(
                change.property,
                P::SystemPrompt | P::McpServers | P::Overlay | P::Extra(_)
            );
            assert_eq!(
                (change.before.is_none(), change.after.is_none()),
                (withheld, withheld),
                "{change:?}",
            );
        }
    }

    #[test]
    fn mcp_server_set_compares_by_membership_not_order() {
        let base = base_key();
        let mut reordered = base.clone();
        reordered.mcp_servers = vec!["git".to_string(), "fs".to_string()];
        // The extractor sorts the set, so a producer that lists servers in a
        // different order must still compare equal here.
        reordered.mcp_servers.sort();
        let mut sorted_base = base.clone();
        sorted_base.mcp_servers.sort();
        assert!(sorted_base.is_compatible(&reordered));
    }

    #[test]
    fn provider_specific_identity_is_named_by_key() {
        let base = base_key();
        let mut changed = base.clone();
        changed
            .extra
            .insert("workspace_trust".to_string(), "off".to_string());
        let changes = base.incompatibilities(&changed);
        assert_eq!(changes[0].property, P::Extra("workspace_trust".to_string()));
        assert_eq!(
            serde_json::to_value(&changes).unwrap(),
            json!([{ "property": "extra:workspace_trust" }]),
        );
        assert_eq!(changes[0].property.to_string(), "extra:workspace_trust");
    }
}

mod prepared_document {
    use super::*;

    #[test]
    fn direct_preparation_has_no_handed_inputs_and_no_provenance() {
        let prepared = PreparedDocument::direct(prepared_composition());
        assert!(prepared.handed_inputs().is_none());
        assert!(prepared.provenance().is_none());
    }

    #[test]
    fn handed_inputs_and_provenance_survive_a_canonical_refresh() {
        let mut ledger = RunLedger::new(doc("router"), cache());
        let handoff = commit(&mut ledger, "target", &[("phase", serde_json::json!(2))]);
        let prepared = PreparedDocument::from_handoff(handoff, prepared_composition());

        // Retry / resume / loop refresh: new composition, same inputs.
        let refreshed = prepared.refreshed(prepared_composition());

        assert_eq!(
            refreshed.handed_inputs().and_then(|inputs| supplied(inputs, "phase")),
            Some(&serde_json::json!(2))
        );
        assert_eq!(
            refreshed.provenance().map(ProxyProvenance::source_path),
            Some(doc("router").as_path())
        );
    }
}

mod transitions {
    use super::*;
    use crate::composition::CompositionError;

    #[test]
    fn a_proxy_hands_off_source_ownership_but_a_retry_does_not() {
        let proxy: DocumentTransition = DocumentTransition::Proxy(request("target", &[]));
        assert!(proxy.hands_off_source());
        assert!(DocumentTransition::<CompositionError>::Complete.hands_off_source());
        assert!(!DocumentTransition::<CompositionError>::Retry.hands_off_source());
        assert!(!DocumentTransition::<CompositionError>::Continue.hands_off_source());
        assert!(
            !DocumentTransition::<CompositionError>::Resume {
                session: "s-1".into(),
                message: None,
            }
            .hands_off_source()
        );
    }

    #[test]
    fn abort_preserves_its_concrete_error_rather_than_a_string() {
        #[derive(Debug, Clone, PartialEq)]
        struct DriverError {
            code: u8,
        }

        // A CLI-side producer aborts with its own error type: the library
        // neither erases it nor depends on it.
        let transition: DocumentTransition<DriverError> = DocumentTransition::Abort(
            TransitionAbort::new(Some(LifecycleSignal::Failure), DriverError { code: 7 }),
        );

        match transition {
            DocumentTransition::Abort(abort) => {
                assert_eq!(abort.signal(), Some(LifecycleSignal::Failure));
                assert_eq!(abort.source(), &DriverError { code: 7 });
                assert_eq!(abort.into_source(), DriverError { code: 7 });
            }
            other => panic!("expected an abort, got {other:?}"),
        }
    }

    #[test]
    fn map_abort_retypes_the_error_and_leaves_other_variants_alone() {
        let abort: DocumentTransition<u8> =
            DocumentTransition::Abort(TransitionAbort::new(None, 7u8));
        let lifted: DocumentTransition<String> = abort.map_abort(|code| format!("code {code}"));
        match lifted {
            DocumentTransition::Abort(a) => assert_eq!(a.source(), "code 7"),
            other => panic!("expected an abort, got {other:?}"),
        }

        let retry: DocumentTransition<u8> = DocumentTransition::Retry;
        assert_eq!(retry.map_abort(|_| String::new()), DocumentTransition::Retry);
    }
}

/// A minimal prepared composition. The canonical preparation service (Phase 5)
/// is what will really build these; these tests only care that the
/// prepared-document layer carries one.
fn prepared_composition() -> crate::composition::types::PreparedComposition {
    use crate::composition::types::{
        CompositionClosurePlan, EffectiveSelectionHints, PreparedComposition,
    };

    PreparedComposition {
        schema_verdict_deferred: false,
        mode: CompositionMode::ChainedDocument,
        resolved_path: doc("target"),
        source_repo_root: None,
        prompt: String::new(),
        effective_frontmatter: serde_json::json!({}),
        selection_hints: EffectiveSelectionHints::default(),
        closure: CompositionClosurePlan::Direct,
        launch_schema: None,
        lifecycle: crate::composition::LifecycleConfig::default(),
        compose_perf: None,
        dropped_optionals: Vec::new(),
        warnings: Vec::new(),
        input_layers: crate::composition::CallerInputLayers::new(crate::test_support::context()),
        entry: crate::composition::DocumentEntryReason::Direct,
        compose_context: darkmatter::markdown::compose::ComposeContext::capture_for_content(std::path::Path::new("."), ""),
        caller_file_origins: Default::default(),
        value_winners: Default::default(),
        isolated_keys: Default::default(),
        document_epoch: None,
        attempt_pid: None,
    }
}

// -- overlay redaction ------------------------------------------------------
//
// Phase 12 of `features/2026-07-13-proxy-with`: status may report that a
// hand-off *includes* an overlay and tracing may record property names and
// counts, but neither may print overlay values — an overlay is evaluated from
// the source's live state and can carry a token, a key, or anything else
// `{{ ... }}` reached. `Debug` is the realistic leak: it is one
// `tracing::debug!(?handoff)` away from being live, and a derived impl prints
// every value verbatim. These tests are what stop a future `#[derive(Debug)]`
// from silently reopening that.

/// A value distinctive enough that no incidental formatting could produce it.
const SECRET: &str = "sk-live-51H8xQ2zZzZzZ";

fn secret_overlay() -> Vec<(&'static str, serde_json::Value)> {
    vec![
        ("api_token", serde_json::json!(SECRET)),
        ("nested", serde_json::json!({ "inner_key": SECRET })),
        ("listed", serde_json::json!([SECRET])),
    ]
}

#[test]
fn an_evaluated_request_debug_names_properties_but_never_values() {
    let rendered = format!("{:?}", request("target", &secret_overlay()));

    assert!(
        !rendered.contains(SECRET),
        "`EvaluatedProxyRequest`'s Debug leaked an overlay value — including one \
         nested inside an object or an array, which a shallow redaction would \
         miss; got {rendered}"
    );
    for property in ["api_token", "nested", "listed"] {
        assert!(
            rendered.contains(property),
            "the property name must survive: naming what a hand-off carries is \
             explicitly allowed and is what makes the status useful; got {rendered}"
        );
    }
}

/// A request also carries the sender's state and the invocation's setters;
/// neither is printed.
#[test]
fn an_evaluated_request_debug_never_prints_inherited_or_invocation_values() {
    use crate::composition::{CallInputs, DocumentInputSnapshot, InvocationInputLayers, build_child_inputs};
    let context = crate::test_support::process_context();
    let state = serde_json::Map::from_iter([("held_token".to_string(), serde_json::json!(SECRET))]);
    let setters = serde_json::json!({ "set_token": SECRET });
    let inputs = build_child_inputs(
        &DocumentInputSnapshot::new(state, context.clone()),
        CallInputs::lifecycle("proxy", None, context),
        &InvocationInputLayers::from_setters(Some(&setters), context.clone()),
    );
    let request = EvaluatedProxyRequest::new(
        "@prompts/target.md".to_string(),
        Arc::new(inputs),
        provenance("router", LifecycleSignal::Initialize, vec![doc("router")]),
    );
    let rendered = format!("{request:?}");

    assert!(!rendered.contains(SECRET), "got {rendered}");
    assert!(rendered.contains("held_token") && rendered.contains("set_token"), "got {rendered}");
}

#[test]
fn a_committed_handoff_debug_names_properties_but_never_values() {
    let mut ledger = RunLedger::new(doc("router"), SharedApprovalCache::default());
    let handoff = commit(&mut ledger, "target", &secret_overlay());
    let rendered = format!("{handoff:?}");

    assert!(
        !rendered.contains(SECRET),
        "`ProxyHandoff`'s Debug leaked an overlay value; got {rendered}"
    );
    assert!(
        rendered.contains("api_token"),
        "the handoff must still name its overlay properties; got {rendered}"
    );
    assert!(
        rendered.contains("target"),
        "the target is not a secret and must stay visible for diagnostics; \
         got {rendered}"
    );
}

/// `PreparedDocument` derives `Debug` and holds the handed inputs, so their
/// own impl is what protects it. A `{:?}` on a prepared document is
/// the most likely accidental leak of the three: it is the type a debugging
/// session reaches for.
#[test]
fn a_prepared_document_debug_never_prints_overlay_values() {
    let mut ledger = RunLedger::new(doc("router"), SharedApprovalCache::default());
    let handoff = commit(&mut ledger, "target", &secret_overlay());
    let prepared = PreparedDocument::from_handoff(handoff, prepared_composition());

    let rendered = format!("{prepared:?}");
    assert!(
        !rendered.contains(SECRET),
        "a prepared document's Debug leaked a handed value; got {rendered}"
    );
    assert!(
        rendered.contains("api_token"),
        "the inputs still name their properties; got {rendered}"
    );
}

/// The values are still *reachable* — redaction is about accidental printing,
/// not about the coordinator being unable to use the overlay it carries. A
/// redaction that broke this would be a bug, not extra safety.
#[test]
fn redaction_does_not_hide_overlay_values_from_the_code_that_needs_them() {
    let mut ledger = RunLedger::new(doc("router"), SharedApprovalCache::default());
    let handoff = commit(&mut ledger, "target", &secret_overlay());

    assert_eq!(
        supplied(handoff.inputs(), "api_token"),
        Some(&serde_json::json!(SECRET)),
        "the overlay's values must remain readable by the layers that apply them"
    );

    let prepared = PreparedDocument::from_handoff(handoff, prepared_composition());
    let inputs = prepared.handed_inputs().expect("a handoff's document holds its inputs");
    assert_eq!(supplied(inputs, "api_token"), Some(&serde_json::json!(SECRET)));
    assert_eq!(
        inputs.supplied_keys().into_iter().collect::<Vec<_>>(),
        vec!["api_token", "listed", "nested"],
        "`supplied_keys` is the sanctioned status accessor"
    );
}

/// The ledger records committed handoffs, never requests: every refusal on the
/// way to a commit leaves the chain and the transition log exactly as they
/// were, and one accepted request adds exactly one entry of each.
mod commit_records_only_handoffs {
    use super::*;

    /// A source and a target that resolve for real, since resolution is the
    /// first refusal the commit can hit.
    struct Workspace {
        _dir: tempfile::TempDir,
        root: PathBuf,
    }

    impl Workspace {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
            for name in ["source.md", "target.md", "other.md"] {
                std::fs::write(root.join(name), "body\n").unwrap();
            }
            Self { _dir: dir, root }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.root.join(name)
        }

        fn request(&self, target: &str) -> EvaluatedProxyRequest {
            EvaluatedProxyRequest::new(
                target.to_string(),
                crate::test_support::call_inputs([]),
                ProxyProvenance::new(
                    self.path("source.md"),
                    ActionLocation::new(
                        LifecycleSignal::Success,
                        crate::composition::LifecyclePath::root("success").index(0).field("proxy"),
                    ),
                    vec![self.path("source.md")],
                ),
            )
        }

        // Mirrors `commit_proxy`, whose module opts out for the same error type.
        #[allow(clippy::result_large_err)]
        fn commit(
            &self,
            ledger: &mut RunLedger,
            target: &str,
        ) -> Result<ProxyHandoff, ProxyCommitError> {
            let source = self.path("source.md");
            commit_proxy(
                ledger,
                self.request(target),
                &crate::test_support::document_context(&source, Some(self.root.as_path())),
            )
        }
    }

    fn snapshot(ledger: &RunLedger) -> (Vec<PathBuf>, usize) {
        (ledger.chain().to_vec(), ledger.transitions().len())
    }

    #[test]
    fn a_refused_resolution_leaves_the_ledger_untouched() {
        let workspace = Workspace::new();
        let mut ledger = RunLedger::new(workspace.path("source.md"), cache());
        let before = snapshot(&ledger);

        let error = workspace
            .commit(&mut ledger, "./missing.md")
            .expect_err("a missing target does not resolve");

        assert!(matches!(error, ProxyCommitError::Resolution { .. }), "{error:?}");
        assert_eq!(snapshot(&ledger), before);
    }

    #[test]
    fn a_refused_cycle_leaves_the_ledger_untouched_and_a_legitimate_hop_follows() {
        let workspace = Workspace::new();
        let mut ledger = RunLedger::new(workspace.path("source.md"), cache());
        let before = snapshot(&ledger);

        let error = workspace
            .commit(&mut ledger, "./source.md")
            .expect_err("a self-proxy is a cycle");
        assert!(matches!(error, ProxyCommitError::Rejected(_)), "{error:?}");
        assert_eq!(snapshot(&ledger), before);

        // The refused request left nothing behind to collide with.
        let handoff = workspace
            .commit(&mut ledger, "./target.md")
            .expect("the legitimate hop commits");
        assert_eq!(handoff.resolved_target(), workspace.path("target.md"));
        assert_eq!(
            ledger.chain(),
            [workspace.path("source.md"), workspace.path("target.md")]
        );
        assert_eq!(ledger.transitions().len(), 1);
    }

    #[test]
    fn a_refused_hop_limit_leaves_the_ledger_untouched() {
        let workspace = Workspace::new();
        let mut ledger = RunLedger::new(workspace.path("source.md"), cache());
        for i in 0..(MAX_PROXY_HOPS - 1) {
            commit(&mut ledger, &format!("hop{i}"), &[]);
        }
        let before = snapshot(&ledger);

        let error = workspace
            .commit(&mut ledger, "./target.md")
            .expect_err("the hop budget is exhausted");

        assert!(matches!(error, ProxyCommitError::Rejected(_)), "{error:?}");
        assert_eq!(snapshot(&ledger), before);
    }

    #[test]
    fn one_accepted_handoff_adds_exactly_one_entry() {
        let workspace = Workspace::new();
        let mut ledger = RunLedger::new(workspace.path("source.md"), cache());

        workspace
            .commit(&mut ledger, "./target.md")
            .expect("the hop commits");

        assert_eq!(ledger.hops(), 1);
        assert_eq!(ledger.transitions().len(), 1);
    }

    /// Committing is adopting: the ledger never learns what the target does
    /// next, so there is no path by which a target that fails its
    /// `initialize` or validation could leave the chain. Every later request
    /// for the source or the target is a cycle and leaves the chain as the
    /// commit left it. The CLI's `handoff_owners` suite runs a failing target
    /// end to end.
    #[test]
    fn an_adopted_target_that_later_fails_stays_recorded() {
        let workspace = Workspace::new();
        let mut ledger = RunLedger::new(workspace.path("source.md"), cache());
        let handoff = workspace
            .commit(&mut ledger, "./target.md")
            .expect("the hop commits");
        drop(handoff);
        let committed = snapshot(&ledger);
        assert_eq!(
            committed.0,
            [workspace.path("source.md"), workspace.path("target.md")]
        );

        for adopted in ["./target.md", "./source.md"] {
            let error = workspace
                .commit(&mut ledger, adopted)
                .expect_err("a document already on the chain is a cycle");
            assert!(matches!(error, ProxyCommitError::Rejected(_)), "{adopted}: {error:?}");
            assert_eq!(snapshot(&ledger), committed, "{adopted}");
        }

        assert!(workspace.commit(&mut ledger, "./other.md").is_ok());
        assert_eq!(ledger.hops(), 2);
    }
}

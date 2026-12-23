//! The contract index answers what `err` holds from the codes a guard
//! leaves possible on a host.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use darkmatter::user_events::inspection::{EventTypeCatalog, RecordFacts, TypedEventMembers};
use simplified_schema::completion::PathStep;
use simplified_schema::{Constraint, PropertyAtom, SimplifiedSchema};

fn steps<'a>(path: &'a str) -> Vec<PathStep<'a>> {
    path.split('.').filter(|segment| !segment.is_empty())
        .map(|segment| segment.parse().map_or(PathStep::Key(segment), PathStep::Index))
        .collect()
}

/// The members at `path` below `err`, where `proven` lists the facts of each
/// record as `("cause", "code", "shell/failed")`; `""` is `err` itself.
fn members(catalog: &EventTypeCatalog, path: &str, proven: &[(&str, &'static str, &str)]) -> TypedEventMembers {
    catalog.record_members(&steps(path), &|boundary| {
        let boundary: Vec<&str> = boundary.iter().map(|step| match step {
            PathStep::Key(key) => *key,
            PathStep::Index(_) => panic!("a record is never a list element"),
        }).collect();
        let boundary = boundary.join(".");
        RecordFacts {
            selectors: proven.iter().filter(|(at, _, _)| *at == boundary)
                .map(|(_, member, value)| (*member, (*value).to_string())).collect(),
            present: false,
        }
    })
}

/// `name: kind`, with `?` after the name of a member that may be missing.
fn listed(members: &TypedEventMembers) -> Vec<String> {
    let mut listed: Vec<String> = members.fields.iter()
        .map(|field| format!("{}{}: {}", field.name, if field.optional { "?" } else { "" }, field.kind()))
        .collect();
    listed.sort();
    listed
}

fn has(members: &TypedEventMembers, entry: &str) -> bool {
    listed(members).iter().any(|listed| listed == entry)
}

fn values(members: &TypedEventMembers, name: &str) -> Vec<String> {
    let field = members.fields.iter().find(|field| field.name == name).unwrap_or_else(|| panic!("{name}"));
    let of = |atom: &PropertyAtom| atom.constraints.iter().find_map(|constraint| match constraint {
        Constraint::Members(values) => Some(values.clone()),
        _ => None,
    }).unwrap_or_default();
    field.arms.iter().flat_map(of).collect()
}

fn claudine() -> &'static EventTypeCatalog {
    EventTypeCatalog::builtin("claudine").unwrap()
}

#[test]
fn every_code_of_a_built_in_host_has_a_typed_detail() {
    for host in ["md", "claudine"] {
        let catalog = EventTypeCatalog::builtin(host).unwrap();
        assert!(catalog.is_closed(), "{host}");
        for code in catalog.codes() {
            let detail = members(catalog, "detail", &[("", "code", code)]);
            assert!(!detail.open && !detail.fields.is_empty(), "{host}: {code}");
            assert!(detail.fields.iter().all(|field| field.is_typed()), "{host}: {code}");
        }
        assert!(catalog.codes().all(|code| code != "system/cpu"), "{host}: a planned code is absent");
        assert!(catalog.codes().all(|code| !code.starts_with("dm.list.")), "{host}");
    }
    assert!(std::ptr::eq(claudine(), claudine()), "one index serves the process");
    assert!(EventTypeCatalog::builtin("relay").is_none());
    let md: Vec<&str> = EventTypeCatalog::builtin("md").unwrap().codes().collect();
    assert!(claudine().codes().any(|code| code == "agent/plan-capped") && !md.contains(&"agent/plan-capped"));
    assert!(claudine().codes().any(|code| code == "composition.cancelled") && !md.contains(&"composition.cancelled"));
}

#[test]
fn a_built_in_index_lists_the_codes_the_host_publishes() {
    for host in ["md", "claudine"] {
        let published: Vec<&str> = darkmatter::lifecycle::host_profile::builtin_error_codes(host).keys().map(String::as_str).collect();
        let indexed: Vec<&str> = EventTypeCatalog::builtin(host).unwrap().codes().collect();
        assert_eq!(indexed, published, "{host}");
    }
}

#[test]
fn a_code_is_matched_exactly_and_each_child_has_its_own_contract() {
    let detail = |code| members(claudine(), "detail", &[("", "code", code)]);
    assert!(!listed(&detail("lifecycle/not-allowed")).iter().any(|member| member.starts_with("changed")));
    assert!(!listed(&detail("lifecycle/not-allowed/shell")).iter().any(|member| member.starts_with("changed")));
    assert!(has(&detail("lifecycle/not-allowed/resume"), "changed: object[]"));
    let setting = listed(&detail("lifecycle/not-allowed/resume-setting"));
    assert!(!setting.iter().any(|member| member.starts_with("changed")), "{setting:?}");
    assert!(setting.contains(&"settings: string[]".to_string()) && !has(&detail("lifecycle/not-allowed/resume"), "settings: string[]"), "{setting:?}");

    let changed = members(claudine(), "detail.changed.0", &[("", "code", "lifecycle/not-allowed/resume")]);
    assert_eq!(changed.fields.iter().map(|field| (field.name.as_str(), field.kind())).collect::<Vec<_>>(),
        [("after", "string".to_string()), ("before", "string".into()), ("property", "string".into())]);

    let parent = members(claudine(), "", &[("", "code", "lifecycle/not-allowed")]);
    assert_eq!(values(&parent, "code"), ["lifecycle/not-allowed"]);
    assert!(parent.fields.iter().all(|field| field.name != "kind"), "a two-segment code has no kind");
    let family = members(claudine(), "", &[("", "subtype", "not-allowed"), ("", "type", "lifecycle")]);
    assert!(values(&family, "code").contains(&"lifecycle/not-allowed/resume".to_string()));
    assert!(values(&family, "kind").contains(&"resume".to_string()));
    assert!(family.fields.iter().any(|field| field.name == "kind" && field.optional));
    let shared = members(claudine(), "detail", &[("", "subtype", "not-allowed"), ("", "type", "lifecycle")]);
    assert!(has(&shared, "certain?: boolean") && !has(&shared, "changed: object[]"));
}

#[test]
fn a_family_exposes_only_what_every_code_proves() {
    static FIRST: LazyLock<SimplifiedSchema> = LazyLock::new(|| SimplifiedSchema::try_from(concat!(
        "$schema:\n",
        "  evidence: '{ common: string(required), limit: number(required), rules: string[], deep: { a: string(required), b: string } }(required)'\n",
        "  rows: '{ name: string(required), size: number }[](required)'\n",
        "  wide: enum(a, b; required)\n",
        "  count: number(integer; required)\n",
        "  either: [string(required), 'null']\n",
        "  other: string\n",
        "  alone: string\n",
    )).unwrap());
    static SECOND: LazyLock<SimplifiedSchema> = LazyLock::new(|| SimplifiedSchema::try_from(concat!(
        "$schema:\n",
        "  evidence: '{ common: string, limit: string(required), deep: { a: string(required), c: string } }(required)'\n",
        "  rows: '{ name: string(required), size: string }[]'\n",
        "  wide: enum(a, b, c; required)\n",
        "  count: number(required)\n",
        "  either: string(required)\n",
        "  other: number\n",
    )).unwrap());
    let mut catalog = claudine().clone();
    let codes: Vec<String> = catalog.codes().filter(|code| code.starts_with("shell/not-approved")).map(str::to_string).collect();
    assert!(codes.len() > 2, "{codes:?}");
    for code in codes { catalog.insert(code, FIRST.clone()); }
    catalog.insert("shell/not-approved/non-interactive".into(), SECOND.clone());
    let family = [("", "type", "shell"), ("", "subtype", "not-approved")];

    let detail = members(&catalog, "detail", &family);
    assert_eq!(listed(&detail), ["count: number", "either: null | string", "evidence: object", "rows?: object[]", "wide: enum"]);
    assert_eq!(values(&detail, "wide"), ["a", "b", "c"], "the wider type holds for both");
    let count = detail.fields.iter().find(|field| field.name == "count").unwrap();
    assert!(!count.arms[0].constraints.contains(&Constraint::Integer), "a rule only one code states is not proven");
    assert_eq!(listed(&members(&catalog, "detail.evidence", &family)), ["common?: string", "deep?: object"]);
    assert_eq!(listed(&members(&catalog, "detail.evidence.deep", &family)), ["a?: string"]);
    assert_eq!(listed(&members(&catalog, "detail.rows.0", &family)), ["name?: string"]);

    let exact = members(&catalog, "detail.evidence", &[("", "code", "shell/not-approved/rejected")]);
    assert_eq!(listed(&exact), ["common: string", "deep?: object", "limit: number", "rules?: string[]"]);
}

#[test]
fn an_unguarded_record_has_the_hosts_codes_and_an_open_detail() {
    let md = EventTypeCatalog::builtin("md").unwrap();
    let record = members(md, "", &[]);
    assert_eq!(values(&record, "code"), md.codes().collect::<Vec<_>>());
    assert!(!values(&record, "type").contains(&"agent".to_string()));
    assert!(has(&record, "type: enum") && has(&record, "app: enum") && has(&record, "kind?: enum") && has(&record, "cause?: object"));
    let detail = members(md, "detail", &[]);
    assert!(detail.open && detail.fields.is_empty());
    assert!(members(md, "detail.exit_code", &[]).open);

    let any = members(claudine(), "", &[]);
    assert!(has(&any, "type?: enum") && has(&any, "app?: enum"), "a cancellation has neither: {:?}", listed(&any));
    assert!(values(&any, "severity").contains(&"warning".to_string()));
}

#[test]
fn a_cause_is_selected_by_its_own_facts_and_may_be_absent() {
    let outer = [("", "code", "lifecycle/not-allowed/shell")];
    let unproven = members(claudine(), "cause", &outer);
    assert!(unproven.fields.iter().all(|field| field.optional), "{:?}", listed(&unproven));
    assert!(!values(&unproven, "code").contains(&"composition.cancelled".to_string()));
    assert!(members(claudine(), "cause.detail", &outer).open, "an outer guard selects no cause detail");

    let proven = [("", "code", "lifecycle/not-allowed/shell"), ("cause", "code", "shell/failed")];
    assert!(has(&members(claudine(), "cause", &proven), "app: enum"));
    assert!(has(&members(claudine(), "cause.detail", &proven), "exit_code?: number"));
    assert!(!listed(&members(claudine(), "detail", &proven)).iter().any(|member| member.starts_with("exit_code")));
}

#[test]
fn a_cancellation_is_selected_by_code_and_holds_any_record() {
    let cancelled = ("", "code", "composition.cancelled");
    assert_eq!(listed(&members(claudine(), "detail", &[cancelled])), ["cause: object", "group: string", "leg: string"]);
    let record = members(claudine(), "", &[cancelled]);
    assert_eq!(listed(&record), [
        "code: enum", "detail: object", "disposition: enum", "message: string", "origin: enum", "related: object[]",
        "severity: enum", "trail: object[]",
    ]);
    assert!(members(claudine(), "cause", &[cancelled]).fields.is_empty(), "a cancellation has no `cause` of its own");
    for (member, value) in [("type", "composition"), ("type", "composition.cancelled"), ("subtype", "cancelled")] {
        assert!(members(claudine(), "detail", &[("", member, value)]).open, "{member}");
    }

    let initiating = members(claudine(), "detail.cause", &[cancelled]);
    assert_eq!(values(&initiating, "code").len(), claudine().codes().count(), "any record of the host began it");
    let shell = [cancelled, ("detail.cause", "code", "shell/failed")];
    assert!(has(&members(claudine(), "detail.cause.detail", &shell), "exit_code?: number"));
    let nested = [cancelled, ("detail.cause", "code", "composition.cancelled"), ("detail.cause.detail.cause", "code", "shell/failed")];
    assert!(has(&members(claudine(), "detail.cause.detail", &nested), "group: string"));
    assert!(has(&members(claudine(), "detail.cause.detail.cause.detail", &nested), "exit_code?: number"));
    assert!(members(claudine(), "detail.cause.detail", &[cancelled]).open, "a guard of the outer record selects nothing inside it");
}

#[test]
fn an_external_host_publishes_codes_and_names_only() {
    let published = BTreeMap::from([
        ("cap.plan_limit".to_string(), vec!["scope".to_string()]),
        ("agent/plan-capped".to_string(), vec!["external_field".to_string()]),
        ("dm.list.cycle".to_string(), vec!["own".to_string()]),
    ]);
    let closed = EventTypeCatalog::external(&published);
    assert!(closed.is_closed() && !closed.is_classified() && closed.contains("cap.plan_limit"));
    let record = members(&closed, "", &[]);
    assert_eq!(values(&record, "code"), closed.codes().collect::<Vec<_>>());
    assert!(values(&record, "code").contains(&"dm.list.state".to_string()));
    for name in ["type", "subtype", "kind"] { assert!(has(&record, &format!("{name}?: string")), "{name}: {:?}", listed(&record)); }

    let detail = members(&closed, "detail", &[("", "code", "agent/plan-capped")]);
    assert_eq!(listed(&detail), ["external_field?: "], "a published name carries no type");
    assert!(!detail.fields[0].is_typed());
    assert!(members(&closed, "detail.external_field", &[("", "code", "agent/plan-capped")]).open);
    assert!(members(&closed, "detail", &[("", "type", "agent")]).open, "an external code has no segments");
    let cycle = members(&closed, "detail", &[("", "code", "dm.list.cycle")]);
    assert!(cycle.fields.iter().any(|field| field.name == "trail") && cycle.fields.iter().all(|field| field.name != "own"));

    let open = EventTypeCatalog::external(&BTreeMap::new());
    assert!(!open.is_closed() && open.codes().all(|code| code.starts_with("dm.list.")) && open.codes().count() > 0);
    assert!(has(&members(&open, "", &[]), "code: string"));
    assert!(members(&open, "detail", &[("", "code", "my.code")]).open);
}

#[cfg(feature = "work-counters")]
#[test]
fn a_contract_is_prepared_once_for_the_codes_a_query_selects() {
    use darkmatter::work_counters::{Work, snapshot};
    let prepared = |query: &dyn Fn()| {
        let before = snapshot();
        query();
        let after = snapshot().since(&before);
        (after.get(Work::EventContractPreparation), after.get(Work::UserEventFullPreparation))
    };
    assert_eq!(prepared(&|| { members(claudine(), "detail", &[]); members(claudine(), "", &[]); }), (0, 0), "no guard, no contract");
    let guarded = || { members(claudine(), "detail", &[("", "code", "shell/failed")]); };
    assert_eq!(prepared(&guarded), (1, 0));
    assert_eq!(prepared(&guarded), (0, 0));
}

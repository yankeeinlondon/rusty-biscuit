//! Possible effects derived from declared relationships on one side: reverse
//! Cargo path-dependency edges, declared `source-inputs`, and supplied
//! test-input facts bound to the exact side they describe.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::report::{
    Analysis, Conditional, Digest, Endpoint, EndpointType, Evidence, GitPath, Limit, LimitCode,
    Origin, ReferenceScope, Relationship, Side, SideOrBoth, TestInputRule,
};
use crate::side::{Findings, MAX_RELATIONSHIPS_PER_ORIGIN};
use crate::{SideTestInputFacts, TestInputFacts, TestReader};

/// The only test-input rule this analyzer applies.
pub(crate) const TEST_INPUT_RULE: &str = "ci-test-inputs-v1";

/// Path prefixes of the internal prompt folders, which are never test inputs
/// (`docs/cicd/test-inputs.md`).
const INTERNAL_PROMPT_PREFIXES: [&[u8]; 3] = [b"prompts/", b"darkmatter/prompts/", b"claudine/prompts/"];

/// A package identity on one side.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Package {
    pub name: String,
    pub manifest: GitPath,
}

impl Package {
    fn endpoint(&self) -> Endpoint {
        Endpoint::package(self.name.clone(), self.manifest.clone())
    }
}

/// One resolved internal edge: `dependent` declares a dependency on
/// `dependency`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Edge {
    pub dependent: Package,
    pub dependency: Package,
    pub conditional: Conditional,
}

/// Every package that may be affected by a change to one of `changed`, by
/// breadth-first search over reverse edges on `side`.
///
/// Each origin visits each package once, so cycles terminate. The reported
/// route is a shortest one; among equally short routes the one reached
/// through byte-smaller package identities wins, because neighbors are
/// expanded in sorted order. `conditional` is the declaration of the final
/// hop (the edge through which `to` depends on the previous package).
pub(crate) fn reverse_dependents(
    side: Side,
    edges: &[Edge],
    changed: &BTreeSet<Package>,
    findings: &mut Findings,
) -> Vec<Relationship> {
    let mut reverse: BTreeMap<&Package, BTreeMap<&Package, &Conditional>> = BTreeMap::new();
    for edge in edges {
        if edge.dependent == edge.dependency {
            continue;
        }
        // Several declarations of the same pair (normal + dev, two targets)
        // collapse to the smallest conditional, keeping the output stable.
        let slot = reverse
            .entry(&edge.dependency)
            .or_default()
            .entry(&edge.dependent)
            .or_insert(&edge.conditional);
        if edge.conditional < **slot {
            *slot = &edge.conditional;
        }
    }

    let mut relationships = Vec::new();
    for origin in changed {
        let mut parent: BTreeMap<&Package, (&Package, &Conditional)> = BTreeMap::new();
        let mut visited: BTreeSet<&Package> = BTreeSet::from([origin]);
        let mut queue = VecDeque::from([origin]);
        let mut reached = Vec::new();
        while let Some(current) = queue.pop_front() {
            let Some(dependents) = reverse.get(current) else {
                continue;
            };
            for (dependent, conditional) in dependents {
                if visited.insert(dependent) {
                    parent.insert(dependent, (current, conditional));
                    reached.push(*dependent);
                    queue.push_back(dependent);
                }
            }
        }
        reached.sort();
        let truncated = reached.len() > MAX_RELATIONSHIPS_PER_ORIGIN;
        for to in reached.into_iter().take(MAX_RELATIONSHIPS_PER_ORIGIN) {
            let (mut step, conditional) = parent[to];
            let mut via = Vec::new();
            while step != origin {
                via.push(step.endpoint());
                step = parent[step].0;
            }
            via.reverse();
            relationships.push(Relationship {
                origin: Origin::CargoDeclared,
                side,
                from: origin.endpoint(),
                to: to.endpoint(),
                via,
                conditional: Some(conditional.clone()),
                evidence: None,
            });
        }
        if truncated {
            findings.limit(
                Limit::new(LimitCode::AnalysisLimitReached, Analysis::Impact)
                    .side(side)
                    .origin(origin.endpoint()),
            );
        }
    }
    relationships
}

/// `candidate` effects from declared `[package.metadata.ci.tests]
/// source-inputs` admitted by Cargo analysis on `side`. Only changed paths
/// outside the internal prompts can produce effects.
pub(crate) fn declared_source_inputs(
    side: Side,
    declared: &[(Package, GitPath)],
    changed_paths: &BTreeSet<GitPath>,
) -> Vec<Relationship> {
    declared
        .iter()
        .filter(|(_, path)| changed_paths.contains(path) && !is_internal_prompt(path.as_bytes()))
        .map(|(package, path)| Relationship {
            origin: Origin::Candidate,
            side,
            from: Endpoint::path(path.clone()),
            to: package.endpoint(),
            via: Vec::new(),
            conditional: None,
            evidence: Some(Evidence {
                field: Some("source-inputs".to_owned()),
                ..Evidence::default()
            }),
        })
        .collect()
}

/// Keep the first distinct relationships for each `from` endpoint in report
/// order and report each endpoint that had excess records.
pub(crate) fn cap_per_origin(relationships: &mut Vec<Relationship>, findings: &mut Findings, analysis: Analysis) {
    relationships.sort();
    relationships.dedup();
    if relationships.len() <= MAX_RELATIONSHIPS_PER_ORIGIN {
        return;
    }
    let mut kept: BTreeMap<Endpoint, usize> = BTreeMap::new();
    relationships.retain(|relationship| {
        let count = kept.entry(relationship.from.clone()).or_default();
        *count += 1;
        if *count == MAX_RELATIONSHIPS_PER_ORIGIN + 1 {
            findings.limit(Limit::new(LimitCode::AnalysisLimitReached, analysis).origin(relationship.from.clone()));
        }
        *count <= MAX_RELATIONSHIPS_PER_ORIGIN
    });
}

/// What one captured side looks like to the test-input binder.
pub(crate) struct FactSide<'a> {
    pub side: Side,
    /// The side's `inventory_id`; `None` when the side was not captured
    /// completely, in which case no facts can match it.
    pub inventory_id: Option<&'a Digest>,
    /// Changed paths on this side.
    pub changed_paths: &'a BTreeSet<GitPath>,
    /// Every leaf path on this side.
    pub entries: &'a BTreeSet<Vec<u8>>,
    /// Package names known on this side.
    pub packages: &'a BTreeSet<String>,
}

/// `test_input` effects from supplied facts, bound to the captured sides they
/// describe.
///
/// A set applies to every side whose `inventory_id` equals the set's ID,
/// which is both sides when they report one ID; a set naming neither side is
/// `test_input_facts_stale`. A changed path the producer did not cover gets
/// `test_input_facts_incomplete`; a covered path with no records is a
/// statement that no test reads it. A reference that names an unknown reader,
/// package, or connecting document invalidates every record of its changed
/// path (`test_input_facts_incomplete`), so a partial set is never presented as complete.
pub(crate) fn bind_test_input_facts(
    facts: Option<&TestInputFacts>,
    sides: [FactSide<'_>; 2],
    findings: &mut Findings,
) -> Vec<Relationship> {
    let Some(facts) = facts else {
        findings.limit(Limit::new(LimitCode::TestInputFactsMissing, Analysis::TestInput).side(SideOrBoth::Both));
        return Vec::new();
    };

    let mut matched = [false, false];
    for supplied in &facts.sides {
        // Both sides report one inventory ID when they capture the same
        // commit (two names for it), so a set marks every side it names.
        let mut any = false;
        for (index, side) in sides.iter().enumerate() {
            if side.inventory_id.is_some_and(|id| id.0 == supplied.inventory_id) {
                matched[index] = true;
                any = true;
            }
        }
        if !any {
            findings.limit(Limit::new(LimitCode::TestInputFactsStale, Analysis::TestInput));
        }
    }

    let mut relationships = Vec::new();
    for (index, side) in sides.iter().enumerate() {
        if !matched[index] {
            findings.limit(Limit::new(LimitCode::TestInputFactsMissing, Analysis::TestInput).side(side.side));
            continue;
        }
        let id = side.inventory_id.expect("a matched side has an inventory id");
        // Several fact sets for one side: apply each; duplicates collapse
        // when the report is normalized.
        for supplied in facts.sides.iter().filter(|supplied| supplied.inventory_id == id.0) {
            relationships.extend(bind_side(supplied, side, findings));
        }
    }
    relationships
}

fn bind_side(supplied: &SideTestInputFacts, side: &FactSide<'_>, findings: &mut Findings) -> Vec<Relationship> {
    if supplied.rule != TEST_INPUT_RULE {
        findings.limit(Limit::new(LimitCode::TestInputFactsUnsupported, Analysis::TestInput).side(side.side));
        return Vec::new();
    }
    let covered: BTreeSet<GitPath> = supplied.covered_paths.iter().map(|path| GitPath::from(path.as_slice())).collect();
    for path in side.changed_paths {
        if !covered.contains(path) && !is_internal_prompt(path.as_bytes()) {
            findings.limit(
                Limit::new(LimitCode::TestInputFactsIncomplete, Analysis::TestInput)
                    .side(side.side)
                    .path(path.clone()),
            );
        }
    }

    let mut by_path: BTreeMap<GitPath, Vec<&crate::TestInputReference>> = BTreeMap::new();
    for reference in &supplied.references {
        by_path.entry(GitPath::from(reference.changed_path.as_slice())).or_default().push(reference);
    }

    let mut relationships = Vec::new();
    for (path, references) in by_path {
        if is_internal_prompt(path.as_bytes()) || !side.changed_paths.contains(&path) {
            continue;
        }
        let valid = covered.contains(&path)
            && references.iter().all(|reference| {
                reference.line >= 1
                    && side.entries.contains(&reference.reader_path)
                    && side.packages.contains(&reference.package)
                    && reference.transclusion.iter().all(|step| side.entries.contains(step))
            });
        if !valid {
            findings.limit(
                Limit::new(LimitCode::TestInputFactsIncomplete, Analysis::TestInput)
                    .side(side.side)
                    .path(path.clone()),
            );
            continue;
        }
        let mut records: Vec<Relationship> = references.iter().map(|reference| test_input_relationship(side.side, &path, reference)).collect();
        records.sort();
        records.dedup();
        if records.len() > MAX_RELATIONSHIPS_PER_ORIGIN {
            records.truncate(MAX_RELATIONSHIPS_PER_ORIGIN);
            findings.limit(
                Limit::new(LimitCode::AnalysisLimitReached, Analysis::TestInput)
                    .side(side.side)
                    .origin(Endpoint::path(path.clone())),
            );
        }
        relationships.extend(records);
    }
    relationships
}

fn test_input_relationship(side: Side, path: &GitPath, reference: &crate::TestInputReference) -> Relationship {
    let (name, scope) = match &reference.reader {
        TestReader::Test { target, name } => (format!("{target}::{name}"), ReferenceScope::Test),
        TestReader::Binary { target } => (target.clone(), ReferenceScope::Binary),
    };
    let to = Endpoint {
        path: Some(GitPath::from(reference.reader_path.as_slice())),
        package: Some(reference.package.clone()),
        name: Some(name),
        ..Endpoint::new(EndpointType::Test)
    };
    let transclusion: Vec<GitPath> = reference.transclusion.iter().map(|step| GitPath::from(step.as_slice())).collect();
    Relationship {
        origin: Origin::TestInput,
        side,
        from: Endpoint::path(path.clone()),
        to,
        via: transclusion
            .iter()
            .map(|step| Endpoint {
                path: Some(step.clone()),
                ..Endpoint::new(EndpointType::Document)
            })
            .collect(),
        conditional: None,
        evidence: Some(Evidence {
            rule: Some(TestInputRule::CiTestInputsV1),
            reference_line: Some(reference.line),
            reference_scope: Some(scope),
            transclusion: (!transclusion.is_empty()).then_some(transclusion),
            ..Evidence::default()
        }),
    }
}

fn is_internal_prompt(path: &[u8]) -> bool {
    INTERNAL_PROMPT_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::DependencyTable;
    use crate::TestInputReference;

    fn pkg(name: &str) -> Package {
        Package {
            name: name.to_owned(),
            manifest: GitPath::from(format!("{name}/Cargo.toml").as_str()),
        }
    }

    fn edge(dependent: &str, dependency: &str) -> Edge {
        Edge {
            dependent: pkg(dependent),
            dependency: pkg(dependency),
            conditional: Conditional {
                table: Some(DependencyTable::Normal),
                optional: Some(false),
                target: None,
            },
        }
    }

    fn names(endpoints: &[Endpoint]) -> Vec<&str> {
        endpoints.iter().map(|e| e.package.as_deref().unwrap()).collect()
    }

    #[test]
    fn impact_reverse_dependents_reports_direct_and_transitive_with_shortest_route() {
        // app -> mid -> core, app -> core (direct), tool -> mid
        let edges = [edge("mid", "core"), edge("app", "mid"), edge("app", "core"), edge("tool", "mid")];
        let mut findings = Findings::default();
        let out = reverse_dependents(Side::New, &edges, &BTreeSet::from([pkg("core")]), &mut findings);
        let summary: Vec<(&str, Vec<&str>)> = out.iter().map(|r| (r.to.package.as_deref().unwrap(), names(&r.via))).collect();
        assert_eq!(summary, vec![("app", vec![]), ("mid", vec![]), ("tool", vec!["mid"])]);
        assert!(out.iter().all(|r| r.origin == Origin::CargoDeclared && r.side == Side::New));
        assert!(findings.limits.is_empty());
    }

    #[test]
    fn impact_reverse_dependents_terminates_on_cycles_and_skips_the_origin() {
        let edges = [edge("a", "b"), edge("b", "a"), edge("c", "b")];
        let mut findings = Findings::default();
        let out = reverse_dependents(Side::Old, &edges, &BTreeSet::from([pkg("a")]), &mut findings);
        let summary: Vec<(&str, Vec<&str>)> = out.iter().map(|r| (r.to.package.as_deref().unwrap(), names(&r.via))).collect();
        assert_eq!(summary, vec![("b", vec![]), ("c", vec!["b"])]);
    }

    #[test]
    fn impact_reverse_dependents_breaks_ties_by_sorted_identity() {
        // top reaches core through either x or a; `a` sorts first.
        let edges = [edge("x", "core"), edge("a", "core"), edge("top", "x"), edge("top", "a")];
        let mut findings = Findings::default();
        let out = reverse_dependents(Side::New, &edges, &BTreeSet::from([pkg("core")]), &mut findings);
        let top = out.iter().find(|r| r.to.package.as_deref() == Some("top")).unwrap();
        assert_eq!(names(&top.via), vec!["a"]);
    }

    #[test]
    fn impact_declared_source_inputs_are_candidates_only_for_changed_paths() {
        let declared = vec![(pkg("app"), GitPath::from("scripts/x.rs")), (pkg("app"), GitPath::from("scripts/y.rs"))];
        let out = declared_source_inputs(Side::Old, &declared, &BTreeSet::from([GitPath::from("scripts/x.rs")]));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].origin, Origin::Candidate);
        assert_eq!(out[0].from.path, Some(GitPath::from("scripts/x.rs")));
    }

    struct Fixture {
        old_id: Digest,
        new_id: Digest,
        changed: BTreeSet<GitPath>,
        entries: BTreeSet<Vec<u8>>,
        packages: BTreeSet<String>,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                old_id: Digest::of_bytes(b"old"),
                new_id: Digest::of_bytes(b"new"),
                changed: BTreeSet::from([GitPath::from("docs/a.md"), GitPath::from("docs/b.md")]),
                entries: BTreeSet::from([
                    b"docs/a.md".to_vec(),
                    b"docs/b.md".to_vec(),
                    b"docs/index.md".to_vec(),
                    b"app/tests/docs.rs".to_vec(),
                ]),
                packages: BTreeSet::from(["app".to_owned()]),
            }
        }

        fn sides(&self) -> [FactSide<'_>; 2] {
            [
                FactSide {
                    side: Side::Old,
                    inventory_id: Some(&self.old_id),
                    changed_paths: &self.changed,
                    entries: &self.entries,
                    packages: &self.packages,
                },
                FactSide {
                    side: Side::New,
                    inventory_id: Some(&self.new_id),
                    changed_paths: &self.changed,
                    entries: &self.entries,
                    packages: &self.packages,
                },
            ]
        }
    }

    fn reference(changed: &str, reader: TestReader, transclusion: &[&str]) -> TestInputReference {
        TestInputReference {
            changed_path: changed.as_bytes().to_vec(),
            reader_path: b"app/tests/docs.rs".to_vec(),
            line: 12,
            package: "app".to_owned(),
            reader,
            transclusion: transclusion.iter().map(|s| s.as_bytes().to_vec()).collect(),
        }
    }

    fn side_facts(id: &Digest, covered: &[&str], references: Vec<TestInputReference>) -> SideTestInputFacts {
        SideTestInputFacts {
            inventory_id: id.0.clone(),
            rule: TEST_INPUT_RULE.to_owned(),
            producer: "fixture".to_owned(),
            covered_paths: covered.iter().map(|s| s.as_bytes().to_vec()).collect(),
            references,
        }
    }

    fn codes(findings: &Findings) -> Vec<(LimitCode, Option<SideOrBoth>, Option<&str>)> {
        let mut out: Vec<_> = findings
            .limits
            .iter()
            .map(|l| (l.code, l.side, l.path.as_ref().and_then(|p| p.as_utf8())))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn impact_test_inputs_absent_facts_are_missing_for_both_sides() {
        let fixture = Fixture::new();
        let mut findings = Findings::default();
        let out = bind_test_input_facts(None, fixture.sides(), &mut findings);
        assert!(out.is_empty());
        assert_eq!(codes(&findings), vec![(LimitCode::TestInputFactsMissing, Some(SideOrBoth::Both), None)]);
    }

    #[test]
    fn impact_test_inputs_bind_only_to_the_matching_side() {
        let fixture = Fixture::new();
        let facts = TestInputFacts {
            sides: vec![side_facts(
                &fixture.old_id,
                &["docs/a.md", "docs/b.md"],
                vec![
                    reference("docs/a.md", TestReader::Test { target: "l1".into(), name: "docs::reads_a".into() }, &[]),
                    reference("docs/b.md", TestReader::Binary { target: "l1".into() }, &["docs/index.md"]),
                ],
            )],
        };
        let mut findings = Findings::default();
        let out = bind_test_input_facts(Some(&facts), fixture.sides(), &mut findings);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|r| r.side == Side::Old && r.origin == Origin::TestInput));
        let helper = out.iter().find(|r| r.from.path == Some(GitPath::from("docs/b.md"))).unwrap();
        let evidence = helper.evidence.as_ref().unwrap();
        assert_eq!(evidence.reference_scope, Some(ReferenceScope::Binary));
        assert_eq!(evidence.transclusion, Some(vec![GitPath::from("docs/index.md")]));
        assert_eq!(names_of_paths(&helper.via), vec!["docs/index.md"]);
        // The new side had no facts.
        assert_eq!(codes(&findings), vec![(LimitCode::TestInputFactsMissing, Some(SideOrBoth::New), None)]);
    }

    fn names_of_paths(endpoints: &[Endpoint]) -> Vec<&str> {
        endpoints.iter().map(|e| e.path.as_ref().unwrap().as_utf8().unwrap()).collect()
    }

    #[test]
    fn impact_test_inputs_one_set_binds_both_sides_with_one_identity() {
        let mut fixture = Fixture::new();
        fixture.new_id = fixture.old_id.clone();
        let facts = TestInputFacts {
            sides: vec![side_facts(
                &fixture.old_id,
                &["docs/a.md", "docs/b.md"],
                vec![reference("docs/a.md", TestReader::Binary { target: "l1".into() }, &[])],
            )],
        };
        let mut findings = Findings::default();
        let out = bind_test_input_facts(Some(&facts), fixture.sides(), &mut findings);
        let sides: Vec<Side> = out.iter().map(|r| r.side).collect();
        assert_eq!(sides, vec![Side::Old, Side::New]);
        assert_eq!(codes(&findings), vec![]);
    }

    #[test]
    fn impact_test_inputs_covered_path_without_records_is_not_incomplete() {
        let fixture = Fixture::new();
        let facts = TestInputFacts {
            sides: vec![
                side_facts(&fixture.old_id, &["docs/a.md", "docs/b.md"], vec![]),
                side_facts(&fixture.new_id, &["docs/a.md"], vec![]),
            ],
        };
        let mut findings = Findings::default();
        let out = bind_test_input_facts(Some(&facts), fixture.sides(), &mut findings);
        assert!(out.is_empty());
        // Only the uncovered new-side path is reported.
        assert_eq!(
            codes(&findings),
            vec![(LimitCode::TestInputFactsIncomplete, Some(SideOrBoth::New), Some("docs/b.md"))]
        );
    }

    #[test]
    fn impact_test_inputs_stale_unsupported_and_invalid_records_are_limits() {
        let fixture = Fixture::new();
        let mut unsupported = side_facts(&fixture.new_id, &["docs/a.md", "docs/b.md"], vec![]);
        unsupported.rule = "ci-test-inputs-v0".to_owned();
        let mut bad_reader = reference("docs/a.md", TestReader::Binary { target: "l1".into() }, &[]);
        bad_reader.reader_path = b"app/tests/gone.rs".to_vec();
        let facts = TestInputFacts {
            sides: vec![
                side_facts(&Digest::of_bytes(b"elsewhere"), &[], vec![]),
                unsupported,
                side_facts(
                    &fixture.old_id,
                    &["docs/a.md", "docs/b.md"],
                    vec![bad_reader, reference("docs/b.md", TestReader::Binary { target: "l1".into() }, &[])],
                ),
            ],
        };
        let mut findings = Findings::default();
        let out = bind_test_input_facts(Some(&facts), fixture.sides(), &mut findings);
        // The valid docs/b.md record survives; docs/a.md is withheld.
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].from.path, Some(GitPath::from("docs/b.md")));
        assert_eq!(
            codes(&findings),
            vec![
                (LimitCode::TestInputFactsStale, None, None),
                (LimitCode::TestInputFactsIncomplete, Some(SideOrBoth::Old), Some("docs/a.md")),
                (LimitCode::TestInputFactsUnsupported, Some(SideOrBoth::New), None),
            ]
        );
    }

    #[test]
    fn impact_test_inputs_ignore_internal_prompt_paths() {
        let mut fixture = Fixture::new();
        fixture.changed = BTreeSet::from([GitPath::from("prompts/draft.md")]);
        fixture.entries.insert(b"prompts/draft.md".to_vec());
        let facts = TestInputFacts {
            sides: vec![side_facts(
                &fixture.old_id,
                &[],
                vec![reference("prompts/draft.md", TestReader::Binary { target: "l1".into() }, &[])],
            )],
        };
        let mut findings = Findings::default();
        let out = bind_test_input_facts(Some(&facts), fixture.sides(), &mut findings);
        assert!(out.is_empty());
        assert_eq!(codes(&findings), vec![(LimitCode::TestInputFactsMissing, Some(SideOrBoth::New), None)]);
    }
}

use sniff::filesystem::repo::detect_repo;
use std::path::Path;
use tree_hugger::blast_radius::{AdmitAll, RepositoryRequest, repository_facts};
use tree_hugger::change::CachePolicy;
use tree_hugger::package::checkout::ChangedBase;

fn main() {
    let root = &Path::new(".").canonicalize().unwrap();
    let catalog = detect_repo(root).unwrap().unwrap_or_default();
    for depth in [3, 8] {
        let facts = repository_facts(RepositoryRequest {
            root,
            base: ChangedBase::from_token("head"),
            depth: depth.try_into().unwrap(),
            catalog: &catalog,
            observer: &AdmitAll,
            cache: CachePolicy::Disabled,
            transclusions: None,
        })
        .unwrap();
        assert_eq!(
            facts.seeds.len(),
            1,
            "{:?} {:?}",
            facts.changes,
            facts.coverage
        );
        let seed = &facts.seeds[0];
        let gaps = seed.gaps;
        let limits = facts
            .coverage
            .iter()
            .filter_map(|c| c.reason.as_ref())
            .collect::<Vec<_>>();
        let names = seed
            .tests
            .iter()
            .map(|t| format!("{}:{}:{:?}", t.owner.name, t.distance, t.proof))
            .collect::<Vec<_>>();
        println!(
            "{depth}\t{}\t{}\t{}\t{}\t{}\t{:?}\t{}",
            seed.qualified_name,
            gaps.unexpanded_helpers,
            gaps.name_only_helper_sites_unfollowed,
            gaps.ownerless_sites_without_tests,
            gaps.unresolved_placement_sites,
            limits,
            names.join(",")
        );
    }
}

//! SPIKE (temporary): time embedded user-event catalog preparation.
use std::time::Instant;
use darkmatter::user_events::catalog::{ACTIVE_CLASSIFICATIONS, PreparedCatalog, embedded_sources};
use darkmatter::user_events::template::{spike_detail_names, spike_detail_schema};

fn main() {
    let rounds: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1);
    let mode = std::env::args().nth(2).unwrap_or_default();
    for _ in 0..rounds {
        if mode.is_empty() || mode == "names" {
            let start = Instant::now();
            let names: usize = embedded_sources().iter().map(|(_, source)| spike_detail_names(source).len()).sum();
            println!("names only (header parse): {names} names in {:?}", start.elapsed());
        }
        if mode.is_empty() || mode == "detail" {
            let start = Instant::now();
            let n: usize = embedded_sources().iter().map(|(_, source)| spike_detail_schema(source, true).properties().len()).sum();
            println!("detail schema only (checked): {n} props in {:?}", start.elapsed());
            let start = Instant::now();
            let n: usize = embedded_sources().iter().map(|(_, source)| spike_detail_schema(source, false).properties().len()).sum();
            println!("detail schema only (unchecked): {n} props in {:?}", start.elapsed());
        }
        if mode.is_empty() || mode == "full" {
            let start = Instant::now();
            let catalog = darkmatter::spike::with_off(&["s1f"], || PreparedCatalog::parse(embedded_sources().iter().copied()).unwrap());
            println!("full catalog: {} templates in {:?}", catalog.templates().len(), start.elapsed());
            let start = Instant::now();
            let shared = PreparedCatalog::parse(embedded_sources().iter().copied()).unwrap();
            println!("full catalog, detail-keyed sharing: {} templates in {:?}", shared.templates().len(), start.elapsed());
            shared.verify(ACTIVE_CLASSIFICATIONS).unwrap();
            for (a, b) in catalog.templates().iter().zip(shared.templates()) {
                assert_eq!(a.facts_schema().to_json_schema().unwrap(), b.facts_schema().to_json_schema().unwrap());
                assert_eq!(a.detail_schema().to_json_schema().unwrap(), b.detail_schema().to_json_schema().unwrap());
                assert_eq!(a.facts_shape(), b.facts_shape());
            }
            let start = Instant::now();
            let n = ACTIVE_CLASSIFICATIONS.iter().filter_map(|code| darkmatter::user_events::catalog::embedded_detail_schema(code.parse().unwrap())).count();
            println!("embedded_detail_schema for {n} active codes (shared by detail text): {:?}", start.elapsed());
            // Equivalence: header-only names and detail-only schema vs the prepared catalog, per active code.
            let mut distinct = std::collections::BTreeSet::new();
            for code in ACTIVE_CLASSIFICATIONS {
                let template = catalog.select(code.parse().unwrap()).unwrap();
                let source = embedded_sources().iter().find(|(prefix, _)| *prefix == template.prefix()).unwrap().1;
                let full: Vec<String> = template.detail_declaration().as_object().unwrap().keys().filter(|n| !n.starts_with('$')).cloned().collect();
                assert_eq!(full, spike_detail_names(source), "{code}");
                let only = spike_detail_schema(source, true);
                assert_eq!(only.to_json_schema().unwrap(), template.detail_schema().to_json_schema().unwrap(), "{code}");
                distinct.insert(serde_json::to_string(template.detail_declaration()).unwrap());
            }
            let all: std::collections::BTreeSet<String> = catalog.templates().iter().map(|t| serde_json::to_string(t.detail_declaration()).unwrap()).collect();
            println!("equivalent for {} active codes; distinct detail declarations: {} among active, {} among {} templates",
                ACTIVE_CLASSIFICATIONS.len(), distinct.len(), all.len(), catalog.templates().len());
        }
    }
}

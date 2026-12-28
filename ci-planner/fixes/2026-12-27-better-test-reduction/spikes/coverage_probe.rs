use std::collections::BTreeMap;
use tree_hugger::blast_radius::snapshot::{SnapshotRequest, SnapshotView, analyze};

struct Files(BTreeMap<String, Vec<u8>>);
impl SnapshotView for Files {
    fn files_under(&self, dir: &str) -> Vec<String> {
        self.0
            .keys()
            .filter(|k| dir.is_empty() || k.starts_with(&format!("{dir}/")))
            .cloned()
            .collect()
    }
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.get(path).cloned())
    }
}
fn main() {
    let changed = String::from("src/sample.rs");
    let head = Files(BTreeMap::from([
        (
            "Cargo.toml".into(),
            b"[package]\nname='probe'\nversion='0.1.0'\nedition='2024'\n".to_vec(),
        ),
        ("src/lib.rs".into(), b"mod sample;\n".to_vec()),
        (changed.clone(), std::fs::read("sample.rs").unwrap()),
    ]));
    let mut base = Files(head.0.clone());
    base.0
        .insert(changed.clone(), std::fs::read("base.rs").unwrap());
    for n in [1, 3, 8] {
        let r = analyze(SnapshotRequest {
            directory: "",
            base: &base,
            head: &head,
            changed: std::slice::from_ref(&changed),
            depth: n.try_into().unwrap(),
        })
        .unwrap();
        assert!(r.errors.is_empty() && r.limits.is_empty(), "{r:?}");
        for c in r.changes {
            let tests = c
                .tests
                .iter()
                .map(|t| t.name.as_deref().unwrap())
                .collect::<Vec<_>>();
            println!(
                "{n}\t{}\t{:?}\t{:?}\t{}",
                c.line,
                c.subject,
                c.uncertainties,
                tests.join(",")
            );
        }
    }
}

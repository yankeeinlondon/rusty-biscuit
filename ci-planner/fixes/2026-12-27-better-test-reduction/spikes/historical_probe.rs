use std::collections::{BTreeMap, HashSet};
use std::io::{self, BufRead};
use tree_hugger::blast_radius::snapshot::{ChangeSubject, SnapshotRequest, SnapshotView, analyze};

struct View(BTreeMap<String, Vec<u8>>);
impl SnapshotView for View {
    fn files_under(&self, directory: &str) -> Vec<String> {
        self.0
            .keys()
            .filter(|k| directory.is_empty() || k.starts_with(&format!("{directory}/")))
            .cloned()
            .collect()
    }
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.get(path).cloned())
    }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let directory = args.next().unwrap();
    let changed: Vec<_> = args.collect();
    let mut input = io::stdin().lock();
    let mut view = || {
        let mut files = BTreeMap::new();
        loop {
            let mut line = String::new();
            input.read_line(&mut line).unwrap();
            if line == "\n" {
                break;
            }
            let (size, path) = line.strip_suffix('\n').unwrap().split_once(' ').unwrap();
            let mut data = vec![0; size.parse().unwrap()];
            std::io::Read::read_exact(&mut input, &mut data).unwrap();
            files.insert(path.to_string(), data);
        }
        View(files)
    };
    let base = view();
    let head = view();
    let r = analyze(SnapshotRequest {
        directory: &directory,
        base: &base,
        head: &head,
        changed: &changed,
        depth: 3.try_into().unwrap(),
    })
    .unwrap();
    let mut reached = HashSet::new();
    let mut symbols = 0;
    let mut empty = 0;
    let mut uncertain = 0;
    let mut reasons = std::collections::BTreeSet::new();
    for c in &r.changes {
        symbols += usize::from(matches!(c.subject, ChangeSubject::Declaration { .. }));
        empty += usize::from(c.tests.is_empty());
        uncertain += usize::from(!c.uncertainties.is_empty());
        for u in &c.uncertainties {
            reasons.insert(format!("{u:?}").split(' ').next().unwrap().to_owned());
        }
        reached.extend(c.tests.iter());
    }
    println!(
        "{},{symbols},{empty},{uncertain},{},{},{},{}",
        r.changes.len(),
        r.limits.len() + r.errors.len(),
        r.tests.len(),
        reached.len(),
        reasons.into_iter().collect::<Vec<_>>().join("+")
    );
}

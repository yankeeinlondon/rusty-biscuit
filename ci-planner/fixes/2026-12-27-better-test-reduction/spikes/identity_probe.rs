use biscuit_hash::sha256_hash_bytes as hash;
use evidence_client::git_inputs::{
    GitObjects, GixObjects, InputIdentity, Listing, ObjectId, ls_tree, path_identity, read_now,
};
use std::{
    collections::{BTreeSet, HashMap},
    env, fs,
    path::Path,
    time::Instant,
};
use tree_sitter::{Node, Parser};

const PATHS: &[&str] = &[
    "darkmatter/lib",
    "tree-hugger/lib",
    "ci-planner/lib",
    "evidence-client/lib",
    "biscuit-terminal/lib",
    "tools/test-toolkit",
];
const VERSION: &str = "scratch-rust-v1";
fn syntax(node: Node, input: &[u8], out: &mut Vec<u8>) {
    let text = &input[node.byte_range()];
    if matches!(node.kind(), "line_comment" | "block_comment") {
        if !matches!(text.get(2), Some(b'/' | b'!' | b'*')) {
            return;
        }
    }
    out.extend_from_slice(&node.kind_id().to_le_bytes());
    if node.child_count() == 0
        || node.kind().ends_with("_literal")
        || matches!(node.kind(), "line_comment" | "block_comment")
    {
        out.extend_from_slice(&(text.len() as u64).to_le_bytes());
        out.extend_from_slice(text);
    } else {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            syntax(child, input, out);
        }
        out.extend_from_slice(&u16::MAX.to_le_bytes());
    }
}

fn normalized(parser: &mut Parser, source: &[u8]) -> String {
    let tree = parser.parse(source, None).unwrap();
    if tree.root_node().has_error() {
        return "raw".into();
    }
    let mut bytes = vec![];
    syntax(tree.root_node(), source, &mut bytes);
    hash(&bytes)
}

fn selected<'a>(oid: &'a str, digest: &'a str, reads_bytes: bool) -> &'a str {
    if reads_bytes || digest == "raw" {
        oid
    } else {
        digest
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap();
    let cachefile = args.next().unwrap();
    let git = GixObjects::open(Path::new(".")).unwrap();
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let start = Instant::now();
    let mut cache = HashMap::<String, String>::new();
    let disk = mode == "disk";
    if disk && Path::new(&cachefile).exists() {
        let data = fs::read_to_string(&cachefile).unwrap();
        let mut rows = data.lines();
        assert_eq!(rows.next(), Some(VERSION));
        for line in rows {
            let (oid, digest) = line.split_once(' ').unwrap();
            cache.insert(oid.to_owned(), digest.to_owned());
        }
    }
    let initial = cache.len();
    let mut visited = 0;
    let mut hits = 0;
    let mut raw = 0;
    let mut seconds = 0.;
    let mut nbytes = 0;
    let mut witness = None;
    let paths: Vec<String> = PATHS.iter().map(|p| p.to_string()).collect();
    for arg in args {
        let commit = ObjectId(arg);
        let then = Instant::now();
        if mode == "current" {
            let InputIdentity::Proved(d) = read_now(path_identity(&git, &commit, &paths)).unwrap()
            else {
                panic!()
            };
            println!("{} {d}", commit.0);
        } else {
            let Listing::Lines(lines) = read_now(ls_tree(&git, &commit, PATHS)).unwrap().unwrap()
            else {
                panic!()
            };
            let mut out = BTreeSet::new();
            for line in lines {
                if mode == "mirror" || !line.ends_with(".rs") || !line.starts_with("100") {
                    out.insert(line);
                    continue;
                }
                let (left, path) = line.split_once('\t').unwrap();
                let (prefix, oid) = left.rsplit_once(' ').unwrap();
                visited += 1;
                let digest = if let Some(d) = cache.get(oid) {
                    hits += 1;
                    d.clone()
                } else {
                    let bytes = read_now(git.blob(&ObjectId(oid.into()))).unwrap().unwrap();
                    nbytes += bytes.len();
                    let t = Instant::now();
                    let d = normalized(&mut parser, &bytes);
                    seconds += t.elapsed().as_secs_f64();
                    if mode != "none" {
                        cache.insert(oid.into(), d.clone());
                    }
                    d
                };
                if digest == "raw" {
                    raw += 1;
                }
                if path == "ci-planner/lib/src/lib.rs" {
                    witness = Some((oid.to_string(), digest.clone()));
                }
                out.insert(format!(
                    "{prefix} {}\t{path}",
                    selected(
                        oid,
                        &digest,
                        path == "ci-planner/lib/src/lib.rs"
                            && commit.0 == "5dccc3d7963460a8c6223d709878c3bdec6f6f51"
                    )
                ));
            }
            let domain = if mode == "mirror" {
                "gate-input/v2"
            } else {
                VERSION
            };
            println!(
                "{} {}",
                commit.0,
                hash(
                    format!(
                        "{domain}\n{}",
                        out.into_iter().collect::<Vec<_>>().join("\n")
                    )
                    .as_bytes()
                )
            );
        }
        eprintln!("{} {:.5}s", &commit.0[..10], then.elapsed().as_secs_f64());
    }
    if disk && cache.len() != initial {
        let mut lines = format!("{VERSION}\n");
        for (oid, d) in cache.iter() {
            lines.push_str(&format!("{oid} {d}\n"));
        }
        fs::write(&cachefile, lines).unwrap();
    }
    eprintln!(
        "{mode} {:.5}s visits {visited} misses {} hits {hits} initial {initial} raw {raw} bytes {nbytes} syntax {seconds:.5}s",
        start.elapsed().as_secs_f64(),
        visited - hits
    );
    if let Some((oid, d)) = witness {
        let source = read_now(git.blob(&ObjectId(oid.clone()))).unwrap().unwrap();
        assert_eq!(normalized(&mut parser, &source), d);
        assert_ne!(d, "raw");
        let inputs = [false, true, false].map(|read| selected(&oid, &d, read));
        assert_eq!(inputs, [d.as_str(), oid.as_str(), d.as_str()]);
        println!("observer {}", inputs.join(" "));
    }
}

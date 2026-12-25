//! SPIKE (temporary): one-pass HTML reference extraction, equivalence and timing over a corpus.
use std::time::{Duration, Instant};
use darkmatter::markdown::reference::{extract_document_references, spike};

fn main() {
    let root = std::env::args().nth(1).expect("root");
    let listing = std::process::Command::new("git").args(["ls-files", "*.md"]).current_dir(&root).output().unwrap();
    let files: Vec<String> = String::from_utf8(listing.stdout).unwrap().lines().map(str::to_owned).collect();
    let (mut old, mut new, mut mdast, mut pulldown, mut alt, mut alt2) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut differ2 = 0usize;
    let (mut bytes, mut with_lt, mut records, mut differ, mut alt_differ, mut read) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut alt_examples = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(std::path::Path::new(&root).join(file)) else { continue };
        read += 1; bytes += text.len(); with_lt += usize::from(text.contains('<'));
        let t = Instant::now(); let a = spike::extract_old(&text); old += t.elapsed();
        let t = Instant::now(); let b = spike::extract_with_off(&text, &["s2p", "s2i"]); new += t.elapsed();
        let t = Instant::now(); spike::parse_mdast_only(&text); mdast += t.elapsed();
        let t = Instant::now(); spike::pulldown_only(&text); pulldown += t.elapsed();
        let t = Instant::now(); let c = extract_document_references(&text); alt += t.elapsed();
        let t = Instant::now(); let d = spike::extract_with_off(&text, &["s2i"]); alt2 += t.elapsed();
        if a != d { differ2 += 1; }
        records += a.records.len();
        if a != b { differ += 1; eprintln!("DIFF one-pass: {file}"); }
        if a != c { alt_differ += 1; if alt_examples.len() < 12 { alt_examples.push(file.clone()); } }
    }
    println!("files {read} ({with_lt} contain '<'), {:.1} MB, {records} records", bytes as f64 / 1e6);
    println!("old ten-pass extraction:      {old:?}");
    println!("one-pass extraction (mdast):  {new:?}   differing files: {differ}");
    println!("one parse_mdast per file:     {mdast:?}");
    println!("one pulldown pass per file:   {pulldown:?}");
    println!("one pass, pulldown HTML nodes:              {alt2:?}   differing files: {differ2}");
    println!("one pass, pulldown nodes, shared inert ranges: {alt:?}   differing files: {alt_differ}");
    for file in alt_examples { println!("  pulldown differs: {file}"); }
}

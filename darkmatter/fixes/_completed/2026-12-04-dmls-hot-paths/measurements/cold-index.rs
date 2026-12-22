//! One cold fill of a repository's index, for `cpu-time.py` to time.
//!
//! `cold_index_sample <repository> <fresh store directory> <output.json>`.
//! Build it as `darkmatter/dmls/examples/cold_index_sample.rs`; it is kept here
//! so the package gains no permanent target.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let mut next = |name: &str| args.next().unwrap_or_else(|| panic!("missing argument: {name}"));
    let (root, store, output) = (next("repository"), next("store directory"), next("output file"));
    let (files, cold) = dmls::bench::bench_cold(&root, &store);
    let report = serde_json::json!({ "files": files, "cold": cold });
    std::fs::write(output, serde_json::to_string_pretty(&report).expect("the report serializes"))
        .expect("the report is written");
}

//! Level 1 integration tests for `change-detection`: one test binary.
//!
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

mod analysis;
mod analyze;
mod capture;
mod cargo_identity;
mod common;
mod declaration_spans;
mod declaration_text;
mod document_headers;
mod line_endings;
mod manifest_regions;
mod parse_sharing;
mod rename_routing;
mod reexports;
mod robustness;
mod root_interpretation;
mod target_discovery;
mod test_identities;
mod test_layout;
mod yaml_serializer_guard;

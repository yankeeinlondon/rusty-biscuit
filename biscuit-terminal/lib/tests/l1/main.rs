//! Level 1 integration tests for `biscuit-terminal`, one test binary per
//! execution contract (`2026-09-21-consolidated-test-binaries`).
//!
//! Each module was its own test target before the consolidation and keeps
//! that target's name, which is the first segment of every test path here.
//! `Cargo.toml` sets `autotests = false`, so a file in this directory that is
//! not declared below never compiles; `test_layout.rs` rejects one.

#[path = "../common/mod.rs"]
mod common;
#[path = "../layout_matrix_support/mod.rs"]
mod layout_matrix_support;

mod compose_parity;
mod filesystem_parity;
mod graphics_probe_matrix;
mod graphics_route_matrix;
mod graphics_tmux_matrix;
#[cfg(feature = "image")]
mod horizontal_rule_parity;
mod html_page_example;
mod inline_content_matrix;
mod integration;
mod layout_matrix;
mod level1_apple_terminal_prose;
mod level1_clipboard;
#[cfg(unix)]
mod level1_cursor;
mod level1_graphics_probe;
mod level1_mode_2027;
mod level1_osc4_palette;
#[cfg(unix)]
mod level1_osc_queries;
mod level1_query_budget;
mod level1_terminal_init;
mod level1_terminal_osc_cache;
mod list_parity;
mod metrics_tree_parity;
mod ordered_list_parity;
// Also compiled privately by each `*_parity` module (`#[path]`, with
// `clippy::duplicate_mod` allowed there): each former target ran its own copy
// of these helper tests, and those test paths are kept.
mod parity_helpers;
mod perf_gate;
mod prelude_exports;
mod progress_parity;
mod prose_cells_parity;
mod prose_containers;
mod prose_destination_syntax;
mod prose_destinations;
mod prose_documented_tags;
mod prose_grammar;
mod prose_markdown_breaks;
mod prose_markdown_code_neighbors;
mod prose_markdown_escaping;
mod prose_opacity;
mod prose_wrap_containers;
mod render_comparison;
mod render_terminal_output;
mod render_tree_code_context;
mod output_component_bridge;
mod output_dispatch;
mod render_tree_comment_nodes;
mod render_tree_component_parity;
mod render_tree_diagram_hook;
mod section_parity;
mod status_block_parity;
mod status_parity;
mod table_parity;
mod terminal_image_parity;
mod test_layout;
mod text_block_parity;
mod todo_parity;
mod tree_layout;
mod two_column_markdown_html;
mod two_column_parity;
mod unordered_list_parity;
mod yaml_serializer_guard;

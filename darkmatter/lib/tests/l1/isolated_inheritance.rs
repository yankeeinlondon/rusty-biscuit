//! A child never inherits a key its parent's effective schema, or
//! Darkmatter's baseline, marks `isolated`; every other key still passes
//! down, including the six partial keys a `::file` partial relies on
//! (`replace`, `title`, `description`, `tags`, `draft`, `metadata`). One
//! regression per entry point a parent reaches a child through: runtime
//! transclusion from the body, the prologue, and the epilogue; `as_markdown`;
//! pre-flight shell discovery; and the reference graph.

use std::path::{Path, PathBuf};

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::preflight::collect_shell_commands;
use darkmatter::markdown::compose::{ComposeOptions, ComposeSource};
use darkmatter::markdown::reference::ReferenceGraphOptions;
use tempfile::TempDir;

/// The parent's frontmatter: one schema-isolated key, one baseline-isolated
/// key, an ordinary key, and the six partial keys.
const PARENT: &str = "$schema:\n  guarded: string(isolated)\nguarded: secret\nlast_updated: 2026-01-01\nplain: shared\n\
title: T\ndescription: D\ntags: [a]\ndraft: true\nmetadata:\n  k: v\nreplace:\n  WORD: replaced\n";

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write");
    path
}

fn compose(path: &Path) -> String {
    let request = crate::request_support::request(ComposeOptions::new().with_source_file(path));
    let (composed, _) = Markdown::try_from(path).expect("loads").compose_with(&request).expect("composes");
    composed.content().to_string()
}

/// What the child below renders: `[guarded|last_updated|plain|title|description|tags|draft|metadata.k] WORD`.
const CHILD: &str = "[{{ guarded }}|{{ last_updated }}|{{ plain }}|{{ title }}|{{ description }}|{{ tags[0] }}|{{ draft }}|{{ metadata.k }}] WORD\n";
const INHERITED: &str = "[||shared|T|D|a|true|v] replaced";

#[test]
fn runtime_transclusion_from_the_body_prologue_and_epilogue_filters_isolated_keys() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "child.md", CHILD);
    for (site, frontmatter, body) in [
        ("body", "", "::file ./child.md\n"),
        ("prologue", "prologue: ./child.md\n", "Body.\n"),
        ("epilogue", "epilogue: ./child.md\n", "Body.\n"),
    ] {
        let path = write(dir.path(), "parent.md", &format!("---\n{PARENT}{frontmatter}---\n{body}"));
        let out = compose(&path);
        assert!(out.contains(INHERITED), "{site}: {out}");
        assert!(!out.contains("secret"), "{site}: {out}");
    }
}

#[test]
fn as_markdown_filters_isolated_keys() {
    let dir = TempDir::new().unwrap();
    let content = CHILD.trim_end().replace('"', "\\\"");
    let path = write(dir.path(), "parent.md", &format!("---\n{PARENT}---\n{{{{ as_markdown(\"{content}\") }}}}\n"));
    let out = compose(&path);
    assert!(out.contains("[||shared|T|D|a|true|v]"), "{out}");
    assert!(!out.contains("secret"), "{out}");
}

#[test]
fn preflight_discovery_filters_isolated_keys() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "child.md", "---\nprobe: \"$(echo {{ guarded || 'none' }}-{{ plain }}-{{ title }})\"\n---\n{{ probe }}\n");
    let path = write(dir.path(), "parent.md", &format!("---\n{PARENT}---\n::file ./child.md\n"));
    let request = crate::request_support::request(ComposeOptions::new().with_source_file(&path));
    let entries = collect_shell_commands(&Markdown::try_from(path.as_path()).unwrap(), &request).expect("collects");
    let commands: Vec<&str> = entries.iter().map(|entry| entry.raw_command.as_str()).collect();
    assert!(commands.iter().any(|command| command.contains("none-shared-T")), "{commands:?}");
    assert!(!commands.iter().any(|command| command.contains("secret")), "{commands:?}");
}

#[test]
fn the_reference_graph_filters_isolated_keys() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "child.md", "[g](./g-{{ guarded }}.md) [p](./p-{{ plain }}-{{ title }}.md)\n");
    let path = write(dir.path(), "parent.md", &format!("---\n{PARENT}---\n::file ./child.md\n"));
    let options =
        ReferenceGraphOptions::with_compose(&crate::request_support::request_at(dir.path(), ComposeOptions::new()));
    let graph = Markdown::try_from(path.as_path()).unwrap().reference_graph(options).expect("graph");
    let child = graph
        .iter()
        .find(|node| matches!(&node.source, ComposeSource::File(path) if path.ends_with("child.md")))
        .expect("the child was visited");
    let targets: Vec<&str> = child.local_references.records.iter().filter_map(|record| record.target.raw()).collect();
    assert!(targets.contains(&"./p-shared-T.md"), "{targets:?}");
    assert!(targets.iter().any(|target| target.starts_with("./g-")), "{targets:?}");
    assert!(!targets.iter().any(|target| target.contains("secret")), "{targets:?}");
}

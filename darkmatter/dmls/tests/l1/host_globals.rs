//! Host-global hover and completion come from the namespace files of the
//! registered host that identifies the document ([`crate::claudine_host`]:
//! `seq`, `loop`, and `group`): DMLS reads their members and descriptions
//! from those files, never from a list of its own. A catalog in a schema root
//! supplies no host globals.

use serde_json::Value;

use crate::claudine_host::{bundle, bundle_with_seq, install, marked, namespace};
use crate::common::{LspFixture, LspWorkspace};
use crate::host_fixtures::Bundle;
use crate::registered_host_views::{ROOT_CATALOG, repository, root_catalog};
use crate::union_item_editor::{initialize_params, offset_of, open_text, request};

/// A repository whose home registers `bundle`, if any.
fn session<'w>(workspace: &'w LspWorkspace, bundle: Option<&Bundle>) -> LspFixture<'w> {
    let root = workspace.path();
    match bundle {
        Some(bundle) => install(root, bundle),
        None => repository(root, &[]),
    }
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(initialize_params(root));
    fixture
}

fn hover_text(result: &Value) -> String {
    result["contents"]["value"].as_str().unwrap_or_default().to_string()
}

fn labels(result: &Value) -> Vec<String> {
    let items = result.get("items").unwrap_or(result);
    items
        .as_array()
        .map(|items| items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn document() -> String {
    marked("---\ntitle: steps\n---\n\n{{ seq.index }} and {{ group.failed }} and {{ loop }}\n")
}

#[test]
fn host_global_hover_comes_from_the_registered_namespace_files() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let text = document();
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, Some(&bundle()));
    let (document, _) = open_text(&mut fixture, &workspace, "doc.md", &text);

    let index = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "index", false)));
    assert!(index.contains("**`seq.index`** — `number(integer;min(1))` — The step's one-based position."), "{index}");
    let failed = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "failed", false)));
    assert!(failed.contains("**`group.failed`** — `string[]`"), "{failed}");
    let looped = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "{{ loop", true) - 1));
    assert!(looped.contains("**`loop`** — host global") && looped.contains("`last_exit_code`"), "{looped}");
    fixture.shutdown();
}

/// Republishing the `seq` namespace with an edited description changes the
/// hover: nothing else supplies it. Without the registration, a root-local
/// catalog declaring `seq` gives none.
#[test]
fn an_edited_namespace_changes_the_hover_and_a_root_catalog_gives_none() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let text = document();
    let seq = namespace("seq");
    let edited = seq.replace("The step's one-based position.", "Edited in the namespace.");
    assert_ne!(edited, seq);
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, Some(&bundle_with_seq(&edited)));
    let (document, _) = open_text(&mut fixture, &workspace, "doc.md", &text);
    let index = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "index", false)));
    assert!(index.contains("Edited in the namespace."), "{index}");
    fixture.shutdown();

    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, None);
    crate::registered_host_views::write(
        workspace.path(),
        "schemas/globals.yaml",
        &ROOT_CATALOG.replace("    seq:\n", "    seq:\n        index: \"number -> Edited in the root.\"\n"),
    );
    let (document, _) = open_text(&mut fixture, &workspace, "doc.md", &text);
    let index = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "index", false)));
    assert!(!index.contains("seq.index`** —") && !index.contains("Edited in the root."), "{index}");
    fixture.shutdown();
}

#[test]
fn host_global_completion_offers_the_namespaces_and_members() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, Some(&bundle()));
    let text = marked("---\ntitle: steps\n---\n\n{{ seq.in }} {{ gro }}\n");
    let (document, _) = open_text(&mut fixture, &workspace, "doc.md", &text);
    let members = labels(&request(&mut fixture, "textDocument/completion", &document, offset_of(&text, "seq.in", true)));
    assert!(members.contains(&"seq.index".to_string()), "{members:?}");
    assert!(!members.contains(&"seq.name".to_string()), "{members:?}");
    let roots = labels(&request(&mut fixture, "textDocument/completion", &document, offset_of(&text, "gro", true)));
    assert!(roots.contains(&"group".to_string()), "{roots:?}");
    fixture.shutdown();
}

/// A catalog and its lifecycle artifact in the tree root's `schemas/`, as a
/// host installed them before registration, are neither a trigger nor a
/// host: an authored `seq` is plain data, with nothing reported.
#[test]
fn a_root_local_catalog_is_neither_a_trigger_nor_a_host() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, None);
    root_catalog(workspace.path());
    let text = "---\nseq: authored\n---\n\nBody\n";
    let (_, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert!(diagnostics.is_empty(), "the catalog applies no schema to `seq`: {diagnostics:?}");
    fixture.shutdown();
}

/// The `seq` namespace with its `previous` and `next` members typed by
/// `previous`/`next` (a named type each uses once, the second constrained at
/// its use, when `named`; the same objects written inline otherwise), and
/// `left`/`right` typed by `pair`, a named type used at both.
fn seq_with_stored_members(named: bool) -> String {
    let original = namespace("seq");
    let mut members: Vec<&str> = original
        .lines()
        .skip_while(|line| *line != "$schema:")
        .skip(1)
        .filter(|line| !line.starts_with("    previous:") && !line.starts_with("    next:"))
        .collect();
    let (types, typed) = if named {
        (
            "types:\n    step:\n        name: \"string -> The step's name.\"\n        index: \"number(integer) -> The step's position.\"\n    after:\n        name: \"string -> The next step's name.\"\n    pair:\n        left: string\n        right: string\n",
            "    previous: \"step -> The previous step's row.\"\n    next: \"after(min-keys(1)) -> The next step's row.\"\n",
        )
    } else {
        (
            "types:\n    pair:\n        left: string\n        right: string\n",
            "    previous:\n        $description: The previous step's row.\n        name: \"string -> The step's name.\"\n        index: \"number(integer) -> The step's position.\"\n    next:\n        $description: The next step's row.\n        $constraints: { min-keys: 1 }\n        name: \"string -> The next step's name.\"\n",
        )
    };
    members.push("    left: \"pair -> The left pair.\"");
    members.push("    right: \"pair -> The right pair.\"");
    format!("kind: namespace-schema\nnamespace: seq\n{types}$schema:\n{typed}{}\n", members.join("\n"))
}

/// What the editor offers after `partial` and shows when hovering each of
/// `hovered` in a document identified by the host whose `seq` namespace is
/// `seq`: the completion items in order, and each hover's text.
fn seq_views(seq: &str, partial: &str, hovered: &[&str]) -> (Value, Vec<String>) {
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, Some(&bundle_with_seq(seq)));
    let reads: String = hovered.iter().map(|path| format!("{{{{ {path} }}}} ")).collect();
    let text = marked(&format!("---\ntitle: steps\n---\n\n{{{{ {partial} }}}}\n\n{reads}\n"));
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", &text);
    assert!(
        !diagnostics.iter().any(|d| d["code"].as_str().is_some_and(|code| crate::common::matches_event_prefix(code, "dm.host"))),
        "the host registers: {diagnostics:?}"
    );
    let completion = request(&mut fixture, "textDocument/completion", &document, offset_of(&text, partial, true));
    let completion = completion.get("items").cloned().unwrap_or(completion);
    let hovers = hovered
        .iter()
        .map(|path| {
            let at = offset_of(&text, &format!("{{{{ {path} }}}}"), false) + 3 + path.rfind('.').map_or(0, |dot| dot + 1);
            hover_text(&request(&mut fixture, "textDocument/hover", &document, at))
        })
        .collect();
    fixture.shutdown();
    (completion, hovers)
}

/// A host global member typed by a named type its namespace uses once, even
/// constrained at the use, completes and hovers as the same member written
/// inline: the same labels in the same order, with the same `object` detail;
/// a named type used at two members keeps its name, as before every named
/// type was stored.
#[test]
fn a_single_use_named_member_type_completes_and_hovers_as_written_inline() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let hovered = ["seq.previous", "seq.next", "seq.left"];
    let (named, named_hovers) = seq_views(&seq_with_stored_members(true), "seq.", &hovered);
    let (inline, inline_hovers) = seq_views(&seq_with_stored_members(false), "seq.", &hovered);

    let labels = labels(&named);
    for member in ["seq.previous", "seq.next", "seq.left", "seq.right"] {
        assert!(labels.contains(&member.to_string()), "{labels:?}");
    }
    assert_eq!(named, inline, "completion items, their order, and their details");
    assert_eq!(named_hovers, inline_hovers, "hover");

    let documentation = |items: &Value, label: &str| {
        let item = items.as_array().unwrap().iter().find(|item| item["label"] == label).unwrap();
        item["documentation"].to_string()
    };
    assert!(documentation(&named, "seq.previous").contains("`object` — The previous step's row."), "{named}");
    assert!(named_hovers[0].contains("**`seq.previous`** — `object` — The previous step's row."), "{}", named_hovers[0]);
    // The control: a type used twice is presented by its name.
    assert!(documentation(&named, "seq.left").contains("`pair` — The left pair."), "{named}");
    assert!(named_hovers[2].contains("**`seq.left`** — `pair` — The left pair."), "{}", named_hovers[2]);
}

/// The `current` extension with `claudine_proc` typed by `proc` (a named
/// type used once, when `named`; the same object inline otherwise) and
/// `agent_proc`/`child_proc` by `pid`, a named type used at both.
fn current_with_stored_members(named: bool) -> String {
    let (types, typed) = if named {
        (
            "types:\n    proc:\n        pid: \"number(integer) -> The process id.\"\n    pid:\n        value: number\n",
            "    claudine_proc: \"proc -> The Claudine process.\"\n",
        )
    } else {
        (
            "types:\n    pid:\n        value: number\n",
            "    claudine_proc:\n        $description: The Claudine process.\n        pid: \"number(integer) -> The process id.\"\n",
        )
    };
    format!(
        "kind: namespace-schema\nnamespace: current\nextend: true\n{types}$schema:\n{typed}    claudine_pid: \"pid -> The Claudine pid.\"\n    claudine_ppid: \"pid -> The parent pid.\"\n"
    )
}

/// The same for a host's extension of `current`: completion after
/// `current.cl` and hover on the extension member agree with the inline
/// form, and the twice-used type keeps its name.
#[test]
fn a_single_use_named_current_member_completes_and_hovers_as_written_inline() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let views = |named: bool| {
        let workspace = LspWorkspace::new();
        let current = current_with_stored_members(named);
        let mut fixture = session(&workspace, Some(&crate::current_members::host_extended_by(Some(&current))));
        let text = marked("---\ntitle: pids\n---\n\n{{ current.cl }}\n\n{{ current.claudine_proc }} {{ current.claudine_pid }}\n");
        let (document, _) = open_text(&mut fixture, &workspace, "doc.md", &text);
        let completion = request(&mut fixture, "textDocument/completion", &document, offset_of(&text, "current.cl", true));
        let completion = completion.get("items").cloned().unwrap_or(completion);
        let proc = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "claudine_proc }}", false)));
        let pid = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, "claudine_pid }}", false)));
        fixture.shutdown();
        (completion, proc, pid)
    };
    let (named, named_proc, named_pid) = views(true);
    let (inline, inline_proc, inline_pid) = views(false);

    assert!(labels(&named).contains(&"current.claudine_proc".to_string()), "{named}");
    assert_eq!(named, inline, "completion items, their order, and their details");
    assert_eq!((&named_proc, &named_pid), (&inline_proc, &inline_pid), "hover");
    assert!(named_proc.contains("**`current.claudine_proc`** — `object` — The Claudine process."), "{named_proc}");
    assert!(named_pid.contains("**`current.claudine_pid`** — `pid` — The Claudine pid."), "{named_pid}");
}

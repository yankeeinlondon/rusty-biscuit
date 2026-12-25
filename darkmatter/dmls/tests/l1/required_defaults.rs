//! A property with a resolved `default(...)`, required or not, is present
//! while editing when its value is missing or `null`: expressions read it as
//! non-null and no missing-property diagnostic names it. Hover shows the default on the declaration and on a
//! use, and a default the schema refuses is reported at its declaration,
//! never at a position in the frontmatter that no text holds.
//!
//! Boundary: a real LSP session (`LspFixture`) over a temporary workspace,
//! with `expressions.strict` and `schema.strict` on so both the
//! possibly-null and the missing-required diagnostics are published.

use crate::common;

use common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};

const UNCERTAIN: &str = "expression/arguments/invalid-type";
const MISSING_REQUIRED: &str = "parameters/missing";
const INVALID_DEFAULT: &str = "schema/malformed";

struct Session<'w> {
    fixture: LspFixture<'w>,
    uri: String,
    text: String,
}

impl<'w> Session<'w> {
    fn open(workspace: &'w LspWorkspace, text: &str) -> Self {
        std::fs::write(
            workspace.path().join(".dmls.toml"),
            "[expressions]\nstrict = true\n[schema]\nstrict = true\n",
        )
        .unwrap();
        let path = workspace.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let uri = url::Url::from_file_path(&path).unwrap().as_str().to_string();
        let root_uri = url::Url::from_directory_path(workspace.path()).unwrap();
        let mut fixture = LspFixture::start(workspace);
        fixture.initialize(json!({
            "processId": null,
            "capabilities": { "general": { "positionEncodings": ["utf-8"] } },
            "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "defaults" } ]
        }));
        fixture.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri, "languageId": "markdown", "version": 1, "text": text } }),
        );
        Self { fixture, uri, text: text.to_string() }
    }

    /// The latest published diagnostics.
    fn diagnostics(&mut self) -> Vec<Value> {
        self.fixture.flush_server();
        let mut latest = self.fixture.wait_for_diagnostics_params(&self.uri);
        while let Some(params) = self.fixture.take_buffered_diagnostics(&self.uri) {
            latest = params;
        }
        latest["diagnostics"].as_array().cloned().unwrap_or_default()
    }

    /// The hover Markdown at `nudge` bytes into the first `needle` (ASCII
    /// fixtures, so bytes are UTF-8 characters).
    fn hover(&mut self, needle: &str, nudge: usize) -> String {
        let (line, character) = position(&self.text, needle, nudge);
        let response = self.fixture.request(
            "textDocument/hover",
            json!({ "textDocument": { "uri": self.uri }, "position": { "line": line, "character": character } }),
        );
        response
            .result
            .and_then(|result| result["contents"]["value"].as_str().map(str::to_string))
            .unwrap_or_default()
    }

    fn shutdown(self) {
        self.fixture.shutdown();
    }
}

/// `(line, character)` of `nudge` bytes into the first `needle` of `text`.
fn position(text: &str, needle: &str, nudge: usize) -> (u64, u64) {
    let offset = text.find(needle).unwrap_or_else(|| panic!("`{needle}` is in the document")) + nudge;
    let before = &text[..offset];
    let line = before.matches('\n').count() as u64;
    let character = before.rsplit_once('\n').map_or(before.len(), |(_, last)| last.len()) as u64;
    (line, character)
}

/// `(line, code)` of every diagnostic with one of `codes`, sorted.
fn findings(diagnostics: &[Value], codes: &[&str]) -> Vec<(u64, String)> {
    let mut found: Vec<(u64, String)> = diagnostics
        .iter()
        .filter(|diagnostic| codes.iter().any(|code| crate::common::matches_event_code(diagnostic, code)))
        .map(|diagnostic| {
            assert_eq!(diagnostic["code"], diagnostic["data"]["user_event"]["code"], "{diagnostic:#?}");
            (
                diagnostic["range"]["start"]["line"].as_u64().unwrap(),
                diagnostic["code"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    found.sort();
    found
}

/// `n` is required with a default, `o` optional with one, `w` required with
/// one and written `null`, `p` optional without one, `r` required without
/// one; only `w` is set.
const PRESENCE: &str = "---
$schema:
  n: number(required; default(3))
  o: number(default(3))
  w: number(required; default(3))
  p: number
  r: number(required)
w: null
---

n {{ min(n, 5) }}
o {{ min(o, 5) }}
w {{ min(w, 5) }}
p {{ min(p, 5) }}
r {{ min(r, 5) }}
";

#[test]
fn a_defaulted_property_is_present_and_the_controls_are_still_diagnosed() {
    let workspace = LspWorkspace::new();
    let mut session = Session::open(&workspace, PRESENCE);
    let diagnostics = session.diagnostics();

    let (p_line, _) = position(PRESENCE, "p {{", 0);
    assert_eq!(
        findings(&diagnostics, &[UNCERTAIN]),
        [(p_line, UNCERTAIN.to_string())],
        "a default fills a missing or null value, required or not; only `p` may be null: {diagnostics:#?}"
    );
    let missing: Vec<&str> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, MISSING_REQUIRED))
        .map(|diagnostic| diagnostic["message"].as_str().unwrap())
        .collect();
    assert_eq!(missing, ["\"r\" is a required property"], "the default answers `n` and `w`: {diagnostics:#?}");
    assert!(
        diagnostics.iter().all(|diagnostic| diagnostic["data"]["instance_path"] != json!("/w")),
        "the written null takes the default: {diagnostics:#?}"
    );
    session.shutdown();
}

/// An optional property's default is used now that a missing value takes it,
/// so a default its definition refuses is reported at the declaration. The
/// session publishes diagnostics only; the document on disk is never edited.
#[test]
fn a_refused_optional_default_is_reported_and_the_document_is_unchanged() {
    let text = "---\n$schema:\n  title: string\n  bad: number(min(5); default(3))\ntitle: Plan\n---\n\nbody\n";
    let workspace = LspWorkspace::new();
    let mut session = Session::open(&workspace, text);
    let diagnostics = session.diagnostics();

    let refused: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| crate::common::matches_event_code(diagnostic, INVALID_DEFAULT)).collect();
    assert_eq!(refused.len(), 1, "{diagnostics:#?}");
    assert_eq!(refused[0]["code"], refused[0]["data"]["user_event"]["code"], "{refused:#?}");
    let declaration = "number(min(5); default(3))";
    let (line, start) = position(text, declaration, 0);
    assert_eq!(refused[0]["range"]["start"], json!({ "line": line, "character": start }), "{refused:#?}");
    assert_eq!(refused[0]["data"]["instance_path"], json!("/bad"));
    session.shutdown();
    assert_eq!(std::fs::read_to_string(workspace.path().join("doc.md")).unwrap(), text);
}

#[test]
fn hover_shows_the_default_on_the_declaration_and_on_a_use() {
    let workspace = LspWorkspace::new();
    let mut session = Session::open(&workspace, PRESENCE);

    let declaration = session.hover("  n: number", 2);
    assert!(declaration.contains("Required"), "{declaration}");
    assert!(declaration.contains("Default: _3_"), "{declaration}");
    let usage = session.hover("min(n, 5)", 4);
    assert!(usage.contains("Default: _3_"), "{usage}");
    session.shutdown();
}

#[test]
fn a_refused_default_is_reported_at_its_schema_declaration() {
    let text = "---\n$schema:\n  title: string\n  bad: number(required; min(5); default(3))\ntitle: Plan\n---\n\nbody\n";
    let workspace = LspWorkspace::new();
    let mut session = Session::open(&workspace, text);
    let diagnostics = session.diagnostics();

    let refused: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| crate::common::matches_event_code(diagnostic, INVALID_DEFAULT)).collect();
    assert_eq!(refused.len(), 1, "{diagnostics:#?}");
    assert_eq!(refused[0]["code"], refused[0]["data"]["user_event"]["code"], "{refused:#?}");
    let declaration = "number(required; min(5); default(3))";
    let (line, start) = position(text, declaration, 0);
    assert_eq!(
        refused[0]["range"],
        json!({
            "start": { "line": line, "character": start },
            "end": { "line": line, "character": start + declaration.len() as u64 }
        }),
        "the declaration's value, not the frontmatter mapping: {diagnostics:#?}"
    );
    assert_eq!(refused[0]["data"]["instance_path"], json!("/bad"));
    assert!(refused[0]["message"].as_str().unwrap().contains("/properties/bad/default"), "{refused:#?}");
    session.shutdown();
}

#[test]
fn a_refused_default_in_a_referenced_schema_is_reported_at_the_reference() {
    let text = "---\n$schema: ./defaults.yaml\ntitle: Plan\n---\n\nbody\n";
    let workspace = LspWorkspace::new();
    std::fs::write(
        workspace.path().join("defaults.yaml"),
        "$schema:\n  title: string\n  bad: number(required; min(5); default(3))\n",
    )
    .unwrap();
    let mut session = Session::open(&workspace, text);
    let diagnostics = session.diagnostics();

    let refused: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| crate::common::matches_event_code(diagnostic, INVALID_DEFAULT)).collect();
    assert_eq!(refused.len(), 1, "{diagnostics:#?}");
    assert_eq!(refused[0]["code"], refused[0]["data"]["user_event"]["code"], "{refused:#?}");
    let (line, start) = position(text, "./defaults.yaml", 0);
    assert_eq!(refused[0]["range"]["start"], json!({ "line": line, "character": start }), "{refused:#?}");
    assert_eq!(refused[0]["range"]["end"]["line"], json!(line), "{refused:#?}");
    session.shutdown();
}

/// A file default that is well-formed but cannot be resolved once the
/// completed value is judged (a `vault:` reference with no vault configured)
/// belongs to the default: it is ranged at the declaration and its data names
/// the default. A missing eager default target, like an authored one, is
/// left to `md`.
#[test]
fn an_unresolvable_file_default_is_attributed_to_its_declaration() {
    let declaration = "file(required; eager; default(vault:note.md))";
    let text = format!("---\n$schema:\n  title: string\n  doc: {declaration}\n  absent: file(required; eager; default(./gone.md))\ntitle: Plan\n---\n\nbody\n");
    let workspace = LspWorkspace::new();
    let mut session = Session::open(&workspace, &text);
    let diagnostics = session.diagnostics();

    let attributed: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| diagnostic["data"]["schema_default"].is_object()).collect();
    assert_eq!(attributed.len(), 1, "{diagnostics:#?}");
    let (line, start) = position(&text, declaration, 0);
    assert_eq!(attributed[0]["range"]["start"], json!({ "line": line, "character": start }), "{attributed:#?}");
    assert_eq!(
        attributed[0]["data"]["schema_default"],
        json!({ "path": "doc", "schema_location": "/properties/doc/default" }),
        "{attributed:#?}"
    );
    assert!(attributed[0]["message"].as_str().unwrap().contains("schema default"), "{attributed:#?}");
    assert!(
        diagnostics.iter().all(|diagnostic| diagnostic["data"]["instance_path"] != json!("/absent")),
        "a missing eager target is not an editor error: {diagnostics:#?}"
    );
    session.shutdown();
}

/// A default a `Name@file` import supplies is ranged at the importing
/// declaration, and its data names the file that declares the default.
#[test]
fn an_imported_file_default_names_the_type_file_that_declares_it() {
    let workspace = LspWorkspace::new();
    std::fs::write(
        workspace.path().join("types.yaml"),
        "kind: schema\ntypes:\n  Doc: file(required; eager; default(vault:note.md))\n",
    )
    .unwrap();
    let declaration = "Doc@./types.yaml";
    let text = format!("---\n$schema:\n  doc: {declaration}\n---\n\nbody\n");
    let mut session = Session::open(&workspace, &text);
    let diagnostics = session.diagnostics();

    let attributed: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| diagnostic["data"]["schema_default"].is_object()).collect();
    assert_eq!(attributed.len(), 1, "{diagnostics:#?}");
    let (line, start) = position(&text, declaration, 0);
    assert_eq!(attributed[0]["range"]["start"], json!({ "line": line, "character": start }), "{attributed:#?}");
    let named = attributed[0]["data"]["schema_default"]["schema_file"].as_str().expect("the type file is named");
    assert!(std::path::Path::new(named).ends_with("types.yaml"), "{attributed:#?}");
    assert!(attributed[0]["message"].as_str().unwrap().contains("types.yaml"), "{attributed:#?}");
    session.shutdown();
}

/// An existing entry a pattern key selects is completed with its required
/// child's default, so only the control `r` (required, no default) is
/// reported missing.
#[test]
fn a_required_default_beneath_a_pattern_key_is_present() {
    let text = "---\n$schema: ./defaults.yaml\nx-build: {}\n---\n\nRetries {{ x-build.retries }}\n";
    let workspace = LspWorkspace::new();
    std::fs::write(
        workspace.path().join("defaults.yaml"),
        "$schema:\n  \"<starting::x->\": \"{ retries: number(required; default(3)) }\"\n  r: number(required)\n",
    )
    .unwrap();
    let mut session = Session::open(&workspace, text);
    let diagnostics = session.diagnostics();

    let missing: Vec<(&str, &Value)> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, MISSING_REQUIRED))
        .map(|diagnostic| (diagnostic["message"].as_str().unwrap(), &diagnostic["data"]["instance_path"]))
        .collect();
    assert_eq!(missing, [("\"r\" is a required property", &json!(""))], "the default answers `x-build.retries`: {diagnostics:#?}");
    session.shutdown();
}

/// R3-F1.14: an imported eager default, a plain leaf or one arm of a union,
/// is judged as the file it selects beside the type file that declares it,
/// the only folder holding it, so the editor reports nothing for it.
#[test]
fn an_imported_file_default_is_judged_from_the_type_file_that_declares_it() {
    for spec in ["file(eager; default(./note.md))", "\"file(eager; default(./note.md)) | literal(none)\""] {
        let workspace = LspWorkspace::new();
        std::fs::create_dir_all(workspace.path().join("types")).unwrap();
        std::fs::write(
            workspace.path().join("types").join("types.yaml"),
            format!("kind: schema\ntypes:\n  Paths:\n    spec: {spec}\n    label: string\n"),
        )
        .unwrap();
        std::fs::write(workspace.path().join("types").join("note.md"), "the declaration's note\n").unwrap();
        let text = "---\n$schema:\n  paths: Paths@./types/types.yaml\npaths:\n  label: the note\n---\n\nbody\n";
        let mut session = Session::open(&workspace, text);
        let diagnostics = session.diagnostics();

        assert!(
            diagnostics.iter().all(|diagnostic| !diagnostic["data"]["schema_default"].is_object()
                && !diagnostic["data"]["instance_path"].as_str().is_some_and(|path| path.starts_with("/paths"))),
            "{spec}: {diagnostics:#?}"
        );
        session.shutdown();
    }
}

/// R4-F2.9: a text arm a root-union discriminator selects judges its
/// imported default as the string `./note.md`, though the declaring folder
/// holds `note.md` and the unselected arm types the same position an eager
/// file, so the editor reports nothing for it.
#[test]
fn an_imported_text_default_under_a_selected_text_arm_stays_a_string() {
    let workspace = LspWorkspace::new();
    std::fs::create_dir_all(workspace.path().join("types")).unwrap();
    std::fs::write(
        workspace.path().join("types").join("types.yaml"),
        "kind: schema\ntypes:\n  Text:\n    spec: string(max(12); default(./note.md))\n",
    )
    .unwrap();
    std::fs::write(workspace.path().join("types").join("note.md"), "the declaration's note\n").unwrap();
    let text = "---\n$schema:\n  - kind: literal(file)\n    paths:\n      spec: file(eager)\n  - kind: literal(text)\n    paths: Text@./types/types.yaml\nkind: text\npaths: {}\n---\n\nbody\n";
    let mut session = Session::open(&workspace, text);
    let diagnostics = session.diagnostics();

    assert!(
        diagnostics.iter().all(|diagnostic| !diagnostic["data"]["schema_default"].is_object()
            && !diagnostic["data"]["instance_path"].as_str().is_some_and(|path| path.starts_with("/paths"))),
        "{diagnostics:#?}"
    );
    session.shutdown();
}

/// R4-F1.16: an imported eager default that selects nothing beside the type
/// file that declares it is diagnosed exactly as when no note exists
/// anywhere, though `note.md` sits beside the document: a union leaf's
/// refusal is reported at the importing declaration as the default's, and a
/// plain leaf's missing file stays the value hover's to explain, as any
/// missing eager file is in the editor.
#[test]
fn an_imported_file_default_missing_beside_its_type_file_ignores_the_receivers_note() {
    for (spec, reported) in [("file(eager; default(./note.md))", 0), ("\"file(eager; default(./note.md)) | literal(none)\"", 1)] {
        for receiver_note in [false, true] {
            let workspace = LspWorkspace::new();
            std::fs::create_dir_all(workspace.path().join("types")).unwrap();
            std::fs::write(
                workspace.path().join("types").join("types.yaml"),
                format!("kind: schema\ntypes:\n  Paths:\n    spec: {spec}\n    label: string\n"),
            )
            .unwrap();
            if receiver_note {
                std::fs::write(workspace.path().join("note.md"), "the receiver's note\n").unwrap();
            }
            let text = "---\n$schema:\n  paths: Paths@./types/types.yaml\npaths:\n  label: the note\n---\n\nbody\n";
            let mut session = Session::open(&workspace, text);
            let diagnostics = session.diagnostics();

            let attributed: Vec<&Value> =
                diagnostics.iter().filter(|diagnostic| diagnostic["data"]["schema_default"].is_object()).collect();
            assert_eq!(attributed.len(), reported, "{spec}, receiver note {receiver_note}: {diagnostics:#?}");
            for diagnostic in attributed {
                let (line, start) = position(text, "Paths@./types/types.yaml", 0);
                assert_eq!(diagnostic["range"]["start"], json!({ "line": line, "character": start }), "{diagnostic:#?}");
                assert_eq!(diagnostic["data"]["schema_default"]["path"], "paths.spec", "{diagnostic:#?}");
            }
            session.shutdown();
        }
    }
}

/// R5-F1.17: a file-or-literal default two union arms declare beside
/// different type files is judged beside the arm `kind` selects: the other
/// arm's missing note is no problem, and the selected arm's missing note is
/// attributed to its own declaration.
#[test]
fn a_union_file_default_is_judged_beside_the_selected_arms_type_file() {
    for (present, missing) in [("second", "first"), ("first", "second")] {
        let workspace = LspWorkspace::new();
        for folder in ["first", "second"] {
            std::fs::create_dir_all(workspace.path().join(folder)).unwrap();
            std::fs::write(
                workspace.path().join(folder).join("types.yaml"),
                format!(
                    "kind: schema\ntypes:\n  Tagged:\n    kind: literal({folder})\n    spec: \"file(eager; default(./note.md)) | literal(none)\"\n"
                ),
            )
            .unwrap();
        }
        std::fs::write(workspace.path().join(present).join("note.md"), "the declaration's note\n").unwrap();
        let text = "---\n$schema:\n  paths: \"Tagged@./first/types.yaml | Tagged@./second/types.yaml\"\npaths:\n  kind: second\n---\n\nbody\n";
        let mut session = Session::open(&workspace, text);
        let diagnostics = session.diagnostics();

        let attributed: Vec<&Value> =
            diagnostics.iter().filter(|diagnostic| diagnostic["data"]["schema_default"].is_object()).collect();
        if missing == "first" {
            assert!(attributed.is_empty(), "{diagnostics:#?}");
        } else {
            let [diagnostic] = attributed.as_slice() else { panic!("one refusal expected: {diagnostics:#?}") };
            let named = diagnostic.to_string().replace("\\\\", "/");
            assert!(named.contains("second/types.yaml") && !named.contains("first/types.yaml"), "{diagnostic:#?}");
        }
        session.shutdown();
    }
}

/// R6-F1.21: a file-or-literal default two union alternatives declare one
/// object below `kind`, beside different type files, is attributed to the
/// alternative `kind` selects: with its note missing, `data.schema_default`
/// pairs that alternative's schema location with its type file.
#[test]
fn a_nested_union_file_default_names_the_selected_alternatives_location_and_file() {
    for (kind, definition) in [("second", "Nested-2"), ("first", "Nested")] {
        let workspace = LspWorkspace::new();
        for folder in ["first", "second"] {
            std::fs::create_dir_all(workspace.path().join(folder)).unwrap();
            std::fs::write(
                workspace.path().join(folder).join("types.yaml"),
                format!(
                    "kind: schema\ntypes:\n  Nested:\n    kind: literal({folder})\n    options:\n      spec: \"file(eager; default(./note.md)) | literal(none)\"\n"
                ),
            )
            .unwrap();
            if folder != kind {
                std::fs::write(workspace.path().join(folder).join("note.md"), "the other declaration's note\n").unwrap();
            }
        }
        let text = format!(
            "---\n$schema:\n  paths: \"Nested@./first/types.yaml | Nested@./second/types.yaml\"\npaths:\n  kind: {kind}\n  options: {{}}\n---\n\nbody\n"
        );
        let mut session = Session::open(&workspace, &text);
        let diagnostics = session.diagnostics();

        let attributed: Vec<&Value> =
            diagnostics.iter().filter(|diagnostic| diagnostic["data"]["schema_default"].is_object()).collect();
        let [diagnostic] = attributed.as_slice() else { panic!("{kind}: one refusal expected: {diagnostics:#?}") };
        let default = &diagnostic["data"]["schema_default"];
        assert_eq!(default["path"], "paths.options.spec", "{kind}: {diagnostic:#?}");
        assert_eq!(
            default["schema_location"],
            json!(format!("/$defs/{definition}/properties/options/anyOf/1/properties/spec/default")),
            "{kind}: {diagnostic:#?}"
        );
        let file = default["schema_file"].as_str().unwrap_or_default().replace('\\', "/");
        assert!(file.ends_with(&format!("/{kind}/types.yaml")), "{kind}: {diagnostic:#?}");
        session.shutdown();
    }
}

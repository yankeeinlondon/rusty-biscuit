//! Go-to-definition of Darkmatter's built-in globals and their members lands
//! in the files Darkmatter was compiled from, when the document's repository
//! holds those files, and nowhere else.

use crate::common::LspWorkspace;
use crate::current_members::{CURRENT, defined_at, host, key_in, session};
use crate::claudine_host::marked;
use crate::union_item_editor::{hover, offset_of, open_text, request};
use crate::yaml_document_editor::write;

const CONTEXT: &str = "darkmatter/registration/partials/context-variables.yaml";

/// Reads each built-in root and one of its members. `style` is a `fm` member
/// the document does not set, `title` one it does.
const READS: &str = concat!(
    "---\n",
    "title: \"On {{ ctx.today }}\"\n",
    "---\n\n",
    "{{ ctx.time }} {{ current.time }} {{ ctx.branch }} {{ current.branch }} {{ fm.style }} {{ fm.title }} {{ err.code }} {{ timing.step_ms }}\n\n",
    "{{ ctx }} {{ env }} {{ env.HOME }}\n",
);

type Target = Option<(String, u64, u64, u64)>;

fn keyed(file: &str, text: &str, key: &str) -> Target {
    let (line, character) = key_in(text, key);
    Some((file.to_string(), line, character, character + key.len() as u64))
}

/// The value of a namespace file's `namespace` key.
fn named(root: &str) -> Target {
    Some((format!("{root}.yaml"), 1, 11, 11 + root.len() as u64))
}

#[test]
fn built_in_globals_define_in_the_files_of_a_matching_checkout() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let context = include_str!("../../../registration/partials/context-variables.yaml");
    let fm = include_str!("../../../registration/partials/fm.yaml");
    let error = include_str!("../../../registration/partials/error.yaml");
    let timing = include_str!("../../../registration/partials/timing.yaml");
    let ctx_namespace = include_str!("../../../registration/ctx.yaml");
    let env_namespace = include_str!("../../../registration/env.yaml");
    let files = [
        (CONTEXT, context),
        ("darkmatter/registration/partials/fm.yaml", fm),
        ("darkmatter/registration/partials/error.yaml", error),
        ("darkmatter/registration/partials/timing.yaml", timing),
        ("darkmatter/registration/ctx.yaml", ctx_namespace),
        ("darkmatter/registration/env.yaml", env_namespace),
    ];
    // A Windows checkout may hold the same text with CRLF line endings.
    for line_ending in ["\n", "\r\n"] {
        let workspace = LspWorkspace::new();
        for (path, text) in files {
            write(&workspace.path().join(path), &text.replace('\n', line_ending));
        }
        let mut fixture = session(&workspace, &host(false));
        let (document, _) = open_text(&mut fixture, &workspace, "reads.md", READS);
        for (read, expected) in [
            ("ctx.today", keyed("context-variables.yaml", context, "today")),
            ("ctx.time", keyed("context-variables.yaml", context, "time")),
            ("current.time", keyed("context-variables.yaml", context, "time")),
            ("ctx.branch", keyed("context-variables.yaml", context, "branch")),
            ("current.branch", keyed("context-variables.yaml", context, "branch")),
            ("fm.style", keyed("fm.yaml", fm, "style")),
            ("fm.title", keyed("reads.md", READS, "title")),
            ("err.code", keyed("error.yaml", error, "code")),
            ("timing.step_ms", keyed("timing.yaml", timing, "step_ms")),
            ("ctx }}", named("ctx")),
            ("env }}", named("env")),
            // `env` declares no member.
            ("env.HOME", None),
        ] {
            let end = read.trim_end_matches(" }}").len();
            let at = offset_of(READS, &format!("{{{{ {read}"), false) + 3 + end - 1;
            let found = request(&mut fixture, "textDocument/definition", &document, at);
            assert_eq!(defined_at(&found), expected, "{read} with {line_ending:?}: {found}");
        }
        fixture.shutdown();
    }
}

/// The recorded positions mean nothing in another file, even at the same
/// path; the hover still names the compiled-in one.
#[test]
fn an_unrelated_file_at_the_same_path_is_no_definition() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let context = include_str!("../../../registration/partials/context-variables.yaml");
    let edited = context.replacen("today:", "someday:", 1);
    assert_ne!(edited, context);
    for text in ["kind: schema\ntypes: {}\n", edited.as_str()] {
        let workspace = LspWorkspace::new();
        write(&workspace.path().join(CONTEXT), text);
        let mut fixture = session(&workspace, &host(false));
        let (document, _) = open_text(&mut fixture, &workspace, "reads.md", READS);
        for read in ["ctx.time", "current.time", "ctx.branch", "current.branch"] {
            let at = offset_of(READS, &format!("{{{{ {read}"), false) + 3 + read.len() - 1;
            let found = request(&mut fixture, "textDocument/definition", &document, at);
            assert_eq!(defined_at(&found), None, "{read}: {found}");
            let shown = hover(&mut fixture, &document, read);
            assert!(shown.contains(&format!("Declared in `{CONTEXT}`.")), "{read}: {shown}");
            assert!(!shown.contains("category("), "{read}: {shown}");
        }
        fixture.shutdown();
    }
}

/// A host's `current` member is the host's, in a checkout of Darkmatter too.
#[test]
fn a_host_member_of_current_defines_in_the_hosts_file_beside_the_built_in_ones() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let context = include_str!("../../../registration/partials/context-variables.yaml");
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(CONTEXT), context);
    let mut fixture = session(&workspace, &host(true));
    let text = marked("---\ntitle: pids\n---\n\n{{ current.claudine_pid }} {{ current.time }}\n");
    let (document, _) = open_text(&mut fixture, &workspace, "pids.md", &text);
    for (read, expected) in [
        ("current.claudine_pid", keyed("current.yaml", CURRENT, "claudine_pid")),
        ("current.time", keyed("context-variables.yaml", context, "time")),
    ] {
        let found = request(&mut fixture, "textDocument/definition", &document, offset_of(&text, read, true) - 1);
        assert_eq!(defined_at(&found), expected, "{read}: {found}");
    }
    fixture.shutdown();
}

/// A property the document declares is its own, not the built-in one it
/// replaces.
#[test]
fn a_document_property_is_not_the_built_in_one_of_its_name() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fm = include_str!("../../../registration/partials/fm.yaml");
    let error = include_str!("../../../registration/partials/error.yaml");
    let workspace = LspWorkspace::new();
    write(&workspace.path().join("darkmatter/registration/partials/fm.yaml"), fm);
    write(&workspace.path().join("darkmatter/registration/partials/error.yaml"), error);
    let mut fixture = session(&workspace, &host(false));
    let text = "---\n$schema:\n    style: string\nerr:\n    code: 5\n---\n\n{{ fm.style }} {{ err.code }}\n";
    let (document, _) = open_text(&mut fixture, &workspace, "own.md", text);
    let mut at = |read: &str| {
        let found = request(&mut fixture, "textDocument/definition", &document, offset_of(text, read, true) - 1);
        defined_at(&found)
    };
    assert_eq!(at("fm.style"), None, "typed by the document's schema");
    let own = at("err.code");
    assert!(own.as_ref().is_none_or(|(file, ..)| file == "own.md"), "{own:?}");
    fixture.shutdown();
}

//! A registered host's global catalog, prepared from its
//! `kind: namespace-schema` files (`config::registration::namespaces`), as
//! `load_entries` publishes it: one global per namespace, the digest map its
//! `catalog_hash` covers (transitive imports included), identity independent
//! of the install folder, declaration positions, the namespace envelope and
//! name rules, and the lifecycle artifact's binding to the catalog. Each case
//! makes one edit to the valid `acme` bundle.

use crate::host_fixtures::*;
use darkmatter::config::registration::{HOST_REGISTRATION_CODE, LoadedRegistrations, RegistrationDiagnostic};

const LIFECYCLE: &str = "schemas/globals.lifecycle.json";

/// A second namespace, `loop`.
const LOOP_NAMESPACE: &str = "\
kind: namespace-schema
namespace: loop
$schema:
    index: \"number -> The iteration.\"
";

/// The `acme` bundle with its `run` namespace replaced by `text` and the
/// artifact regenerated for it (which `text` must not import into).
fn with_run(text: &str) -> Bundle {
    Bundle::acme()
        .with_member("schemas/run.yaml", text)
        .with_member(LIFECYCLE, &lifecycle_artifact_for("acme", &[("schemas/run.yaml", text)]))
}

fn load(bundle: &Bundle) -> (Fixture, LoadedRegistrations) {
    let fixture = Fixture::new();
    fixture.install_bundle("host", bundle);
    let loaded = fixture.load();
    (fixture, loaded)
}

/// The one refusal of a load that published nothing.
fn refused(loaded: &LoadedRegistrations) -> &RegistrationDiagnostic {
    assert!(loaded.profiles.is_empty(), "nothing is published: {:?}", loaded.profiles);
    let [diagnostic] = loaded.diagnostics.as_slice() else { panic!("one refusal: {:#?}", loaded.diagnostics) };
    assert_eq!(diagnostic.code, HOST_REGISTRATION_CODE);
    diagnostic
}

/// The one refusal, in the `run` namespace file (`files[3]`).
fn refused_in_run<'a>(fixture: &Fixture, loaded: &'a LoadedRegistrations) -> &'a RegistrationDiagnostic {
    let diagnostic = refused(loaded);
    assert_eq!(diagnostic.file, fixture.path("host/schemas/run.yaml"), "{diagnostic:#?}");
    assert_eq!(diagnostic.member.as_deref(), Some("files[3]"), "{diagnostic:#?}");
    diagnostic
}

// ── the catalog ─────────────────────────────────────────────────────────────

#[test]
fn a_multi_file_catalog_declares_one_global_per_namespace_in_bundle_path_order() {
    let namespaces = [("schemas/loop.yaml", LOOP_NAMESPACE), ("schemas/run.yaml", RUN_NAMESPACE)];
    let bundle = Bundle::acme()
        .with_file("schemas/loop.yaml", LOOP_NAMESPACE)
        .with_member(LIFECYCLE, &lifecycle_artifact_for("acme", &namespaces));

    let (fixture, loaded) = load(&bundle);

    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let profile = &loaded.profiles[0];
    let declared: Vec<(&str, &str)> =
        profile.namespaces().iter().map(|member| (member.namespace.as_str(), member.path.as_str())).collect();
    assert_eq!(declared, [("loop", "schemas/loop.yaml"), ("run", "schemas/run.yaml")]);
    let globals: Vec<&str> = profile.globals().globals().map(|global| global.name()).collect();
    assert_eq!(globals, ["loop", "run"]);
    assert_eq!(profile.catalog_hash(), catalog_hash_of(&namespaces));
    assert_eq!(profile.namespace("loop").map(|member| member.location.clone()), Some(fixture.path("host/schemas/loop.yaml")));
}

#[test]
fn a_global_is_located_at_its_namespace_and_its_members_resolve() {
    let (fixture, loaded) = load(&Bundle::acme());

    let profile = &loaded.profiles[0];
    let run = profile.namespace("run").expect("`run` is declared");
    assert_eq!(run.location, fixture.path("host/schemas/run.yaml"));
    assert_eq!(run.at.as_ref().map(|at| (at.line, at.column)), Some((2, 12)), "at the `namespace` value");
    let global = profile.globals().global("run").expect("the `run` global");
    assert!(global.member("count").is_some(), "{:?}", global.definition());
    assert!(global.member("missing").is_none());
    assert_eq!(global.description(), Some("The current pass."));
    assert!(profile.namespace("loop").is_none());
    let members: Vec<(&str, Option<(usize, usize)>)> =
        run.members.iter().map(|(name, at)| (name.as_str(), at.as_ref().map(|at| (at.line, at.column)))).collect();
    assert_eq!(members, [("count", Some((5, 5)))], "at the member's key");
}

/// An ordinary global's members written inline are located at their keys,
/// quoted or not, never at their values.
#[test]
fn an_inline_global_member_is_located_at_its_key() {
    for (text, total) in [
        ("kind: namespace-schema\nnamespace: run\n$schema: { count: \"number -> The pass.\", total: number }\n", 42),
        ("kind: namespace-schema\nnamespace: run\n$schema: { \"count\": \"number -> The pass.\", 'total': number }\n", 44),
    ] {
        let (_fixture, loaded) = load(&with_run(text));
        assert!(loaded.diagnostics.is_empty(), "{text}: {:#?}", loaded.diagnostics);
        let run = loaded.profiles[0].namespace("run").expect("`run` is declared");
        let members: Vec<(&str, Option<(usize, usize)>)> =
            run.members.iter().map(|(name, at)| (name.as_str(), at.as_ref().map(|at| (at.line, at.column)))).collect();
        assert_eq!(members, [("count", Some((3, 12))), ("total", Some((3, total)))], "{text}");
    }
}

/// A namespace importing a bundled library: the library is in the digest
/// map, so editing it (a legitimate republish) changes `catalog_hash` and
/// leaves an artifact that was not regenerated stale.
#[test]
fn the_catalog_hash_covers_a_transitively_imported_library() {
    let run = "kind: namespace-schema\nnamespace: run\n$schema:\n    count: number\n    widget: widget@./library.yaml\n";
    let covered = catalog_hash_of(&[("schemas/library.yaml", LIBRARY), ("schemas/run.yaml", run)]);
    assert_ne!(covered, catalog_hash_of(&[("schemas/run.yaml", run)]));
    let bundle = Bundle::acme()
        .with_member("schemas/run.yaml", run)
        .with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &covered));
    let (fixture, loaded) = load(&bundle);
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    assert_eq!(loaded.profiles[0].catalog_hash(), covered);
    assert!(loaded.profiles[0].globals().global("run").unwrap().member("widget").is_some(), "the import resolved");

    let edited = LIBRARY.replace("The widget's size.", "Its size.");
    fixture.write_member("host", "schemas/library.yaml", &edited);
    let diagnostic = refused(&fixture.load()).clone();
    assert_eq!(diagnostic.file, fixture.path(&format!("host/{LIFECYCLE}")));
    assert_eq!(diagnostic.member.as_deref(), Some("lifecycle"));
    assert!(diagnostic.message.contains("regenerate the artifact"), "{}", diagnostic.message);

    let republished = catalog_hash_of(&[("schemas/library.yaml", &edited), ("schemas/run.yaml", run)]);
    fixture.write_member("host", LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &republished));
    let reloaded = fixture.load();
    assert!(reloaded.diagnostics.is_empty(), "{:#?}", reloaded.diagnostics);
    assert_eq!(reloaded.profiles[0].catalog_hash(), republished);
    assert_ne!(republished, covered);
}

#[test]
fn one_bundle_installed_in_two_folders_has_one_identity() {
    let fixture = Fixture::new();
    fixture.install("elsewhere/copy");
    let loaded = fixture.load_references(&["../host/darkmatter-host.yaml", "../elsewhere/copy/darkmatter-host.yaml"]);
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let [first, second] = loaded.profiles.as_slice() else { panic!("two profiles: {:?}", loaded.profiles) };
    assert_ne!(first.manifest().path, second.manifest().path);
    assert_eq!(first.revision(), second.revision());
    assert_eq!(first.catalog_hash(), second.catalog_hash());
}

// ── the namespace envelope ──────────────────────────────────────────────────

#[test]
fn an_empty_payload_empty_types_and_absent_optional_fields_are_valid() {
    for text in [
        "kind: namespace-schema\nnamespace: run\ntypes: {}\n$schema: {}\n",
        "kind: namespace-schema\nnamespace: run\n$schema: {}\n",
        "kind: namespace-schema\nnamespace: run\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\ntypes:\n    pass: number\n$schema:\n    count: pass\n",
    ] {
        let (_fixture, loaded) = load(&with_run(text));
        assert!(loaded.diagnostics.is_empty(), "{text}: {:#?}", loaded.diagnostics);
        assert!(loaded.profiles[0].globals().global("run").is_some(), "{text}");
    }
}

#[test]
fn an_explicit_null_or_a_wrong_shape_in_the_envelope_is_refused_in_its_file() {
    for text in [
        "kind: namespace-schema\nnamespace: run\ndescription: null\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\ntypes: null\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\ntypes:\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\ntypes: 7\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\n$schema: null\n",
        "kind: namespace-schema\nnamespace: null\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\n$schema: [count]\n",
        "kind: namespace-schema\nnamespace: run\ntypes: [pass]\n$schema:\n    count: number\n",
        "kind: namespace-schema\n$schema:\n    count: number\n",
        "kind: namespace-schema\nnamespace: run\n$schema:\n    count: number\nextra: 1\n",
    ] {
        let fixture = Fixture::new();
        fixture.write_member("host", "schemas/run.yaml", text);
        refused_in_run(&fixture, &fixture.load());
    }
}

#[test]
fn a_reserved_or_malformed_namespace_name_is_refused_at_the_name() {
    for name in ["fm", "ctx", "env", "current", "local", "err", "timing", "\"null\"", "9run", "run.count"] {
        let fixture = Fixture::new();
        fixture.write_member("host", "schemas/run.yaml", &RUN_NAMESPACE.replace("namespace: run", &format!("namespace: {name}")));
        let diagnostic = refused_in_run(&fixture, &fixture.load()).clone();
        assert_eq!(diagnostic.line, Some(2), "{name}: {diagnostic:#?}");
    }
}

#[test]
fn a_namespace_declared_twice_is_refused_on_every_declaration() {
    let fixture = Fixture::new();
    fixture.install_bundle("host", &Bundle::acme().with_file("schemas/again.yaml", RUN_NAMESPACE));

    let loaded = fixture.load();

    assert!(loaded.profiles.is_empty());
    let mut located: Vec<(std::path::PathBuf, Option<usize>, Option<String>)> =
        loaded.diagnostics.iter().map(|diagnostic| (diagnostic.file.clone(), diagnostic.line, diagnostic.member.clone())).collect();
    located.sort();
    assert_eq!(
        located,
        [
            (fixture.path("host/schemas/again.yaml"), Some(2), Some("files[5]".to_string())),
            (fixture.path("host/schemas/run.yaml"), Some(2), Some("files[3]".to_string())),
        ]
    );
    assert!(loaded.diagnostics.iter().all(|diagnostic| diagnostic.message.contains("namespace `run` is also declared by")));
}

// ── the artifact's binding ──────────────────────────────────────────────────

#[test]
fn an_artifact_binding_a_namespace_the_catalog_lacks_is_refused() {
    let hash = catalog_hash_of(&[("schemas/run.yaml", RUN_NAMESPACE)]);
    let (fixture, loaded) = load(&Bundle::acme().with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run", "walk"], &hash)));
    let diagnostic = refused(&loaded);
    assert_eq!(diagnostic.file, fixture.path(&format!("host/{LIFECYCLE}")));
    assert_eq!(diagnostic.member.as_deref(), Some("lifecycle"));
    assert!(diagnostic.message.contains("binds host global `walk`"), "{}", diagnostic.message);
}

#[test]
fn an_artifact_of_another_host_is_refused_at_the_manifest_host() {
    let (fixture, loaded) =
        load(&Bundle::acme().with_member(LIFECYCLE, &lifecycle_artifact_for("other", &[("schemas/run.yaml", RUN_NAMESPACE)])));
    let diagnostic = refused(&loaded);
    assert_eq!(diagnostic.file, fixture.manifest());
    assert_eq!(diagnostic.member.as_deref(), Some("host"));
    assert!(diagnostic.message.contains("records host `other`"), "{}", diagnostic.message);
}

// ── binding roots are namespace members ─────────────────────────────────────

/// The relay bundle (shaped like Claudine's) with its lifecycle artifact
/// edited by `edit` and the manifest's digest refreshed; the namespace files,
/// and so the artifact's `catalog_hash`, are unchanged.
fn relay_with_artifact(edit: impl FnOnce(&mut serde_json::Value)) -> Bundle {
    let mut artifact: serde_json::Value =
        serde_json::from_str(&relay_lifecycle_artifact()).expect("the relay artifact is JSON");
    edit(&mut artifact);
    let mut text = serde_json::to_string_pretty(&artifact).expect("JSON serializes");
    text.push('\n');
    Bundle::relay().with_member(LIFECYCLE, &text)
}

/// The `events` entry the host spells `name`.
fn event<'a>(artifact: &'a mut serde_json::Value, name: &str) -> &'a mut serde_json::Value {
    artifact["events"]
        .as_array_mut()
        .expect("`events` is an array")
        .iter_mut()
        .find(|entry| entry["name"] == name)
        .expect("the event is listed")
}

/// Renames the declaration `from` of event `name` to `to`.
fn rename_declaration(artifact: &mut serde_json::Value, name: &str, from: &str, to: &str) {
    let declarations = event(artifact, name)["globals"]["declarations"].as_array_mut().expect("declarations");
    let declaration = declarations.iter_mut().find(|declaration| declaration["root"] == from).expect("declared");
    declaration["root"] = serde_json::Value::from(to);
}

/// The one refusal, in the lifecycle artifact at the line and column of the
/// only `"typo_root"` string in it.
fn refused_at_typo_root(bundle: &Bundle) {
    let (fixture, loaded) = load(bundle);
    let diagnostic = refused(&loaded);
    assert_eq!(diagnostic.file, fixture.path(&format!("host/{LIFECYCLE}")), "{diagnostic:#?}");
    assert_eq!(diagnostic.member.as_deref(), Some("lifecycle"), "{diagnostic:#?}");
    assert!(diagnostic.message.contains("binds `typo_root`"), "{}", diagnostic.message);
    let text = &bundle.members[LIFECYCLE];
    let (line, column) = text
        .lines()
        .enumerate()
        .find_map(|(index, line)| line.find("\"typo_root\"").map(|at| (index + 1, line[..at].chars().count() + 1)))
        .expect("the edit is in the artifact");
    assert_eq!((diagnostic.line, diagnostic.column), (Some(line), Some(column)), "{diagnostic:#?}");
}

#[test]
fn an_undeclared_root_on_a_darkmatter_event_is_refused_at_the_binding() {
    refused_at_typo_root(&relay_with_artifact(|artifact| rename_declaration(artifact, "initialize", "timing", "typo_root")));
}

#[test]
fn an_undeclared_root_on_a_host_event_is_refused_at_the_binding() {
    refused_at_typo_root(&relay_with_artifact(|artifact| rename_declaration(artifact, "success", "timing", "typo_root")));
}

#[test]
fn an_undeclared_host_global_is_refused_even_without_an_attached_catalog() {
    let detached = |artifact: &mut serde_json::Value| artifact["global_catalog"] = serde_json::Value::Bool(false);
    let (_fixture, control) = load(&relay_with_artifact(detached));
    assert!(control.diagnostics.is_empty(), "{:#?}", control.diagnostics);
    assert_eq!(control.profiles.len(), 1);

    refused_at_typo_root(&relay_with_artifact(|artifact| {
        detached(artifact);
        artifact["host_globals"] = serde_json::json!(["typo_root"]);
    }));
}

#[test]
fn darkmatter_err_and_timing_bindings_load_unedited() {
    let (_fixture, loaded) = load(&relay_with_artifact(|_| {}));
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let [profile] = loaded.profiles.as_slice() else { panic!("one profile") };
    let registry = profile.lifecycle().registry();
    let id = registry.id("success").expect("the relay registers `success`");
    let roots: Vec<&str> = registry.globals(id).globals().map(|global| global.root()).collect();
    assert_eq!(roots, ["err", "timing"]);
}

// ── extending `current` ─────────────────────────────────────────────────────

/// The control extension of `current`: one named member, and one typed by a
/// bundled library, so the library joins the digest map.
const CURRENT_EXTENSION: &str = "\
# The host's additions to `current`.
kind: namespace-schema
namespace: current
extend: true
description: The acme additions.
$schema:
    acme_pid: \"number(integer; min(1); required) -> The acme process.\"
    gadget: gadget@./library.yaml
";

/// The `acme` bundle with `current` extended by each `(path, text)` and its
/// artifact binding only the ordinary `run` global, hashed over every
/// namespace file and the library the control imports.
fn with_extensions(extensions: &[(&str, &str)]) -> Bundle {
    let mut hashed: Vec<(&str, &str)> = vec![("schemas/library.yaml", LIBRARY), ("schemas/run.yaml", RUN_NAMESPACE)];
    hashed.extend_from_slice(extensions);
    let mut bundle = Bundle::acme();
    for (path, text) in extensions {
        bundle = bundle.with_file(path, text);
    }
    bundle.with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &catalog_hash_of(&hashed)))
}

#[test]
fn an_admitted_extension_adds_members_to_current_and_declares_no_global() {
    use darkmatter::markdown::schemas::catalog::{CurrentMemberOrigin, GlobalCatalog};

    let fixture = Fixture::new();
    fixture.install_bundle("host", &with_extensions(&[("schemas/current.yaml", CURRENT_EXTENSION)]));
    fixture.install_host("other", "other");
    let loaded = fixture.load_references(&["../host/darkmatter-host.yaml", "../other/darkmatter-host.yaml"]);

    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let [acme, other] = loaded.profiles.as_slice() else { panic!("two profiles: {:?}", loaded.profiles) };
    let catalog = acme.globals();
    let globals: Vec<&str> = catalog.globals().map(|global| global.name()).collect();
    assert_eq!(globals, ["run"], "the extension declares no global");
    let extension = catalog.current_extension().expect("`current` is extended");
    assert_eq!(extension.description(), Some("The acme additions."));
    assert_eq!(extension.shape().unwrap().properties.keys().collect::<Vec<_>>(), ["acme_pid", "gadget"]);

    // Base members come first, from Darkmatter's own declaration and table.
    let members: Vec<(&str, CurrentMemberOrigin)> = catalog.current_members().map(|member| (member.name, member.origin)).collect();
    let base = GlobalCatalog::darkmatter().global("current").unwrap().shape().unwrap();
    assert_eq!(members.len(), base.properties.len() + 2);
    assert!(members[..base.properties.len()].iter().all(|(_, origin)| *origin == CurrentMemberOrigin::Base));
    assert_eq!(&members[base.properties.len()..], [("acme_pid", CurrentMemberOrigin::Extension), ("gadget", CurrentMemberOrigin::Extension)]);
    assert_eq!(catalog.current_member("cwd").map(|member| member.origin), Some(CurrentMemberOrigin::Base));
    let gadget = catalog.current_member("gadget").expect("the imported member");
    assert!(matches!(gadget.definition, simplified_schema::PropertyDef::Single(atom) if atom.description.as_deref() == Some("The gadget's name.")), "{:?}", gadget.definition);

    // The member's declaration is located at its key in the installed file.
    let member = acme.namespace("current").expect("the extension file is a namespace member");
    assert!(member.extend);
    assert_eq!(member.location, fixture.path("host/schemas/current.yaml"));
    let located: Vec<(&str, Option<(usize, usize)>)> =
        member.members.iter().map(|(name, at)| (name.as_str(), at.as_ref().map(|at| (at.line, at.column)))).collect();
    assert_eq!(located, [("acme_pid", Some((7, 5))), ("gadget", Some((8, 5)))]);

    // The extension file and the library it imports are hashed.
    assert_eq!(
        acme.catalog_hash(),
        catalog_hash_of(&[
            ("schemas/current.yaml", CURRENT_EXTENSION),
            ("schemas/library.yaml", LIBRARY),
            ("schemas/run.yaml", RUN_NAMESPACE)
        ])
    );

    // Darkmatter's catalog and another host see the built-in members only.
    for (label, catalog) in [("default", GlobalCatalog::darkmatter()), ("other host", other.globals().as_ref())] {
        assert!(catalog.current_extension().is_none(), "{label}");
        assert!(catalog.current_member("acme_pid").is_none(), "{label}");
        assert_eq!(catalog.current_members().count(), base.properties.len(), "{label}");
    }
}

#[test]
fn an_empty_extension_is_valid_and_adds_nothing() {
    let empty = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema: {}\n";
    // Nothing imports the library, so only the two namespace files are hashed.
    let hash = catalog_hash_of(&[("schemas/current.yaml", empty), ("schemas/run.yaml", RUN_NAMESPACE)]);
    let bundle = Bundle::acme()
        .with_file("schemas/current.yaml", empty)
        .with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &hash));
    let (_fixture, loaded) = load(&bundle);
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let catalog = loaded.profiles[0].globals();
    assert!(catalog.current_extension().unwrap().shape().is_some_and(|shape| shape.properties.is_empty()));
}

/// Every refusal of a load whose `schemas/current.yaml` (`files[5]`) holds
/// `text`, as `(line, column, message)`, in report order.
fn extension_refusals(text: &str) -> Vec<(usize, usize, String)> {
    let (fixture, loaded) = load(&with_extensions(&[("schemas/current.yaml", text)]));
    assert!(loaded.profiles.is_empty(), "nothing is published: {:?}", loaded.profiles);
    loaded
        .diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code, HOST_REGISTRATION_CODE);
            assert_eq!(diagnostic.file, fixture.path("host/schemas/current.yaml"), "{text}: {diagnostic:#?}");
            assert_eq!(diagnostic.member.as_deref(), Some("files[5]"), "{diagnostic:#?}");
            (diagnostic.line.expect("a line"), diagnostic.column.expect("a column"), diagnostic.message.clone())
        })
        .collect()
}

/// The one refusal of a load whose `schemas/current.yaml` holds `text`,
/// located at the 1-based `line` and `column`.
fn refused_extension(text: &str, line: usize, column: usize, needle: &str) {
    let refusals = extension_refusals(text);
    let [(found_line, found_column, message)] = refusals.as_slice() else { panic!("one refusal: {refusals:#?}") };
    assert_eq!((*found_line, *found_column), (line, column), "{text}: {message}");
    assert!(message.contains(needle), "{text}: {message}");
}

#[test]
fn current_declared_without_the_extension_form_is_refused_at_its_name() {
    for text in [
        CURRENT_EXTENSION.replace("extend: true\n", ""),
        CURRENT_EXTENSION.replace("extend: true\n", "extend: false\n"),
    ] {
        refused_extension(&text, 3, 12, "write `extend: true`");
    }
}

#[test]
fn extension_mode_on_any_other_root_is_refused_at_extend() {
    for name in ["ctx", "fm", "env", "err", "timing", "run", "acme"] {
        let text = CURRENT_EXTENSION.replace("namespace: current", &format!("namespace: {name}"));
        refused_extension(&text, 4, 9, "accepted only for `current`");
    }
}

/// Block, inline, and quoted inline spellings of one collision are all
/// refused at the authored `cwd` key, never at its value.
#[test]
fn an_extension_member_colliding_with_a_built_in_is_refused_at_its_key() {
    let block = CURRENT_EXTENSION.replace("    gadget: gadget@./library.yaml\n", "    gadget: gadget@./library.yaml\n    cwd: string\n");
    refused_extension(&block, 9, 5, "`current.cwd` is a built-in member");
    let inline = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema: { cwd: \"number(integer)\", acme_pid: number }\n";
    refused_extension(inline, 4, 12, "`current.cwd` is a built-in member");
    let quoted = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema: { \"cwd\": \"number(integer)\", acme_pid: number }\n";
    refused_extension(quoted, 4, 12, "`current.cwd` is a built-in member");
}

/// Every built-in member an extension redeclares is refused, each at its
/// own key, in one load.
#[test]
fn every_built_in_member_an_extension_redeclares_is_refused_at_its_key() {
    let inline = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema: { time: string, cwd: string, acme_pid: number }\n";
    let refusals = extension_refusals(inline);
    let located: Vec<(usize, usize, bool)> =
        refusals.iter().map(|(line, column, message)| (*line, *column, message.contains("is a built-in member"))).collect();
    assert_eq!(located, [(4, 12, true), (4, 26, true)], "{refusals:#?}");
    assert!(refusals[0].2.contains("`current.time`") && refusals[1].2.contains("`current.cwd`"), "{refusals:#?}");

    let block = CURRENT_EXTENSION.replace("    gadget: gadget@./library.yaml\n", "    time: string\n    cwd: string\n");
    let located: Vec<(usize, usize)> = extension_refusals(&block).into_iter().map(|(line, column, _)| (line, column)).collect();
    assert_eq!(located, [(8, 5), (9, 5)]);
}

#[test]
fn an_extension_must_name_every_member() {
    let pattern = CURRENT_EXTENSION.replace("    gadget: gadget@./library.yaml\n", "    \"<string>\": string\n");
    refused_extension(&pattern, 8, 5, "pattern key `<string>`");
    let inline = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema: { \"<string>\": number }\n";
    refused_extension(inline, 4, 12, "pattern key `<string>`");
    let extends = CURRENT_EXTENSION.replace("    gadget: gadget@./library.yaml\n", "    $extends: widget@./library.yaml\n");
    refused_extension(&extends, 8, 5, "root spread or `$extends`");
}

/// A second extension: each extension is refused at its `namespace` value,
/// and each member both write at its key in each file, block or inline,
/// quoted or not.
#[test]
fn a_second_extension_is_refused_on_every_extension_and_each_repeated_member() {
    let disjoint = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema:\n    other_pid: number\n";
    let repeated = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema:\n    acme_pid: number\n";
    let namespaces = vec![("current.yaml", 3, 12), ("more.yaml", 2, 12)];
    let mut cases = vec![
        (CURRENT_EXTENSION.to_string(), disjoint.to_string(), namespaces.clone()),
        (
            CURRENT_EXTENSION.to_string(),
            repeated.to_string(),
            vec![("current.yaml", 3, 12), ("current.yaml", 7, 5), ("more.yaml", 2, 12), ("more.yaml", 5, 5)],
        ),
    ];
    let header = "kind: namespace-schema\nnamespace: current\nextend: true\n";
    for (first, second) in [
        ("$schema: { shared_pid: number, acme_pid: number }\n", "$schema: { shared_pid: string }\n"),
        ("$schema: { \"shared_pid\": number, acme_pid: number }\n", "$schema: { 'shared_pid': string }\n"),
    ] {
        cases.push((
            format!("{header}{first}"),
            format!("{header}{second}"),
            vec![("current.yaml", 2, 12), ("current.yaml", 4, 12), ("more.yaml", 2, 12), ("more.yaml", 4, 12)],
        ));
    }
    cases.push((
        format!("{header}$schema: {{ shared_pid: number }}\n"),
        format!("{header}$schema: {{ other_pid: number }}\n"),
        vec![("current.yaml", 2, 12), ("more.yaml", 2, 12)],
    ));
    for (first, second, expected) in cases {
        let (fixture, loaded) = load(&with_extensions(&[("schemas/current.yaml", &first), ("schemas/more.yaml", &second)]));
        assert!(loaded.profiles.is_empty(), "nothing is published");
        let mut located: Vec<(String, usize, usize)> = loaded
            .diagnostics
            .iter()
            .map(|diagnostic| {
                let file = diagnostic.file.strip_prefix(fixture.path("host/schemas")).unwrap().display().to_string();
                (file, diagnostic.line.expect("located"), diagnostic.column.expect("a column"))
            })
            .collect();
        located.sort();
        let expected: Vec<(String, usize, usize)> =
            expected.into_iter().map(|(file, line, column)| (file.to_string(), line, column)).collect();
        assert_eq!(located, expected, "{first}\n{second}\n{:#?}", loaded.diagnostics);
    }
}

#[test]
fn an_installed_extension_with_malformed_yaml_keeps_the_loaders_position() {
    for (text, line) in [
        (CURRENT_EXTENSION.replace("extend: true\n", "extend: true\nextend: false\n"), 5),
        (format!("{CURRENT_EXTENSION}]garbage\n"), 9),
        (format!("{CURRENT_EXTENSION}---\nkind: namespace-schema\n"), 9),
        (CURRENT_EXTENSION.replace("extend: true", "extend: \"true\""), 4),
    ] {
        let fixture = Fixture::new();
        fixture.install_bundle("host", &with_extensions(&[("schemas/current.yaml", CURRENT_EXTENSION)]));
        fixture.write_member("host", "schemas/current.yaml", &text);
        let diagnostic = refused(&fixture.load()).clone();
        assert_eq!(diagnostic.file, fixture.path("host/schemas/current.yaml"), "{text}: {diagnostic:#?}");
        assert_eq!(diagnostic.line, Some(line), "{text}: {diagnostic:#?}");
    }
}

// ── the extension in a catalog record ───────────────────────────────────────

/// The admitted control's catalog as record JSON.
fn extended_record() -> serde_json::Value {
    use darkmatter::markdown::schemas::catalog::GlobalCatalogRecord;
    let (_fixture, loaded) = load(&with_extensions(&[("schemas/current.yaml", CURRENT_EXTENSION)]));
    serde_json::to_value(GlobalCatalogRecord::of("acme", loaded.profiles[0].globals())).unwrap()
}

fn host_record(value: &serde_json::Value) -> Result<darkmatter::markdown::schemas::catalog::GlobalCatalog, String> {
    let record = serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
    darkmatter::markdown::schemas::catalog::GlobalCatalog::from_host_record(
        record,
        &[darkmatter::markdown::schemas::catalog::GlobalRequirement::shape("run")],
    )
    .map_err(|error| format!("{}: {}", error.pointer, error.message))
}

#[test]
fn an_extension_record_round_trips_and_a_built_in_record_refuses_one() {
    use darkmatter::markdown::schemas::catalog::{GlobalCatalog, GlobalCatalogRecord};
    let value = extended_record();
    let catalog = host_record(&value).expect("the host record is accepted");
    // Write, read, write, read: the record is stable.
    let again = serde_json::to_value(GlobalCatalogRecord::of("acme", &catalog)).unwrap();
    assert_eq!(again, value);
    assert_eq!(host_record(&again).unwrap(), catalog);
    assert!(catalog.current_member("acme_pid").is_some());

    // A built-in catalog records `null`, and refuses any extension.
    let built_in = serde_json::to_value(GlobalCatalogRecord::of("dm", GlobalCatalog::darkmatter())).unwrap();
    assert_eq!(built_in["current_extension"], serde_json::Value::Null);
    let mut absent = value.clone();
    absent.as_object_mut().unwrap().remove("current_extension");
    assert!(host_record(&absent).unwrap_err().contains("current_extension"), "the entry is always written");
    let record: GlobalCatalogRecord = serde_json::from_value(value).unwrap();
    let error = GlobalCatalog::from_record(record, &[darkmatter::markdown::schemas::catalog::GlobalRequirement::shape("run")])
        .expect_err("a built-in catalog extends nothing");
    assert_eq!(error.pointer, "/current_extension");
}

#[test]
fn an_extension_record_breaking_the_rules_is_refused_at_its_entry() {
    type Edit = fn(&mut serde_json::Value);
    let edits: [(&str, Edit); 3] = [
        ("another root", |extension| extension["name"] = "ctx".into()),
        ("a built-in member", |extension| {
            let properties = &mut extension["definition"]["Single"]["ty"]["InlineObject"]["properties"];
            let acme = properties["acme_pid"].clone();
            properties["cwd"] = acme;
        }),
        ("not an object", |extension| extension["definition"]["Single"]["ty"] = serde_json::json!({ "Primitive": "Number" })),
    ];
    for (label, edit) in edits {
        let mut value = extended_record();
        edit(&mut value["current_extension"]);
        let error = host_record(&value).expect_err(label);
        assert!(error.starts_with("/current_extension:"), "{label}: {error}");
    }
}

// ── collisions across a local refusal ───────────────────────────────────────

/// What a refusal of a `current` extension is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Collision {
    /// A built-in member redeclared, at its key.
    BuiltIn,
    /// A second extension, at its `namespace` value.
    Root,
    /// A member two extensions write, at its key in each.
    Member,
    /// Any other refusal.
    Other,
}

/// `current.yaml`: `claudine_pid` (line 5) and `agent_pid` (line 6), then
/// each of `extra`'s lines from line 7.
fn first_extension(extra: &str) -> String {
    format!("kind: namespace-schema\nnamespace: current\nextend: true\n$schema:\n    claudine_pid: number\n    agent_pid: number\n{extra}")
}

/// `telemetry.yaml`: `member` (line 5), then each of `extra`'s lines from
/// line 6.
fn second_extension(member: &str, extra: &str) -> String {
    format!("kind: namespace-schema\nnamespace: current\nextend: true\n$schema:\n    {member}: number\n{extra}")
}

/// Every refusal of a load of the `acme` bundle extended by each
/// `(file, text)`, as `(file, line, column, collision)`, sorted; asserting
/// that nothing is published whenever anything is refused. The artifact is
/// hashed over the namespace files alone: no text here imports the library.
fn collisions(extensions: &[(&str, String)]) -> Vec<(String, usize, usize, Collision)> {
    let paths: Vec<(String, &str)> = extensions.iter().map(|(file, text)| (format!("schemas/{file}"), text.as_str())).collect();
    let mut hashed: Vec<(&str, &str)> = vec![("schemas/run.yaml", RUN_NAMESPACE)];
    let mut bundle = Bundle::acme();
    for (path, text) in &paths {
        hashed.push((path.as_str(), *text));
        bundle = bundle.with_file(path, text);
    }
    let bundle = bundle.with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &catalog_hash_of(&hashed)));
    let (fixture, loaded) = load(&bundle);
    let mut found: Vec<(String, usize, usize, Collision)> = loaded
        .diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code, HOST_REGISTRATION_CODE);
            let file = diagnostic.file.strip_prefix(fixture.path("host/schemas")).unwrap().display().to_string();
            let collision = if diagnostic.message.contains("is a built-in member") {
                Collision::BuiltIn
            } else if diagnostic.message.contains("is also extended by") {
                Collision::Root
            } else if diagnostic.message.contains("is also declared by") {
                Collision::Member
            } else {
                Collision::Other
            };
            (file, diagnostic.line.expect("a line"), diagnostic.column.expect("a column"), collision)
        })
        .collect();
    found.sort();
    assert_eq!(loaded.profiles.is_empty(), !found.is_empty(), "a host is published exactly when nothing is refused: {found:?}");
    found
}

/// Each case loads `current.yaml` and, optionally, `telemetry.yaml`, and
/// lists every refusal it expects. A built-in collision refuses its file
/// locally; the file's root and named members still take part in the
/// host's duplicate checks, so moving the collision between the files, or
/// adding one to both, leaves the root and repeated-member refusals as
/// they are.
macro_rules! collision_cases {
    ($($name:ident: $first:expr, $second:expr => [$(($file:literal, $line:literal, $column:literal, $kind:ident)),* $(,)?];)*) => {$(
        #[test]
        fn $name() {
            let mut extensions = vec![("current.yaml", $first)];
            let second: Option<String> = $second;
            extensions.extend(second.map(|text| ("telemetry.yaml", text)));
            let expected: Vec<(String, usize, usize, Collision)> =
                vec![$(($file.to_string(), $line, $column, Collision::$kind)),*];
            assert_eq!(collisions(&extensions), expected);
        }
    )*};
}

collision_cases! {
    one_extension_alone_is_accepted: first_extension(""), None => [];
    a_built_in_member_alone_is_refused_at_its_key: first_extension("    time: string\n"), None => [
        ("current.yaml", 7, 5, BuiltIn),
    ];
    a_repeated_member_is_refused_with_both_roots: first_extension(""), Some(second_extension("agent_pid", "")) => [
        ("current.yaml", 2, 12, Root), ("current.yaml", 6, 5, Member),
        ("telemetry.yaml", 2, 12, Root), ("telemetry.yaml", 5, 5, Member),
    ];
    a_disjoint_second_extension_is_refused_at_both_roots: first_extension(""), Some(second_extension("project_pid", "")) => [
        ("current.yaml", 2, 12, Root), ("telemetry.yaml", 2, 12, Root),
    ];
    a_built_in_member_in_the_first_extension_hides_no_collision:
        first_extension("    time: string\n"), Some(second_extension("agent_pid", "")) => [
        ("current.yaml", 2, 12, Root), ("current.yaml", 6, 5, Member), ("current.yaml", 7, 5, BuiltIn),
        ("telemetry.yaml", 2, 12, Root), ("telemetry.yaml", 5, 5, Member),
    ];
    a_built_in_member_in_the_second_extension_hides_no_collision:
        first_extension(""), Some(second_extension("agent_pid", "    time: string\n")) => [
        ("current.yaml", 2, 12, Root), ("current.yaml", 6, 5, Member),
        ("telemetry.yaml", 2, 12, Root), ("telemetry.yaml", 5, 5, Member), ("telemetry.yaml", 6, 5, BuiltIn),
    ];
    // `time` is refused as built in, never also as a repeated member.
    built_in_members_in_both_extensions_hide_no_collision:
        first_extension("    time: string\n"), Some(second_extension("agent_pid", "    time: string\n")) => [
        ("current.yaml", 2, 12, Root), ("current.yaml", 6, 5, Member), ("current.yaml", 7, 5, BuiltIn),
        ("telemetry.yaml", 2, 12, Root), ("telemetry.yaml", 5, 5, Member), ("telemetry.yaml", 6, 5, BuiltIn),
    ];
    a_built_in_member_beside_a_disjoint_second_extension_keeps_both_roots:
        first_extension("    time: string\n"), Some(second_extension("project_pid", "")) => [
        ("current.yaml", 2, 12, Root), ("current.yaml", 7, 5, BuiltIn), ("telemetry.yaml", 2, 12, Root),
    ];
}

/// Refusals that end a namespace file's preparation after its name and
/// members are read (a payload that does not resolve, a pattern key, a
/// root spread) still leave the file in the host's duplicate checks.
#[test]
fn a_namespace_refused_in_its_own_file_still_takes_part_in_duplicate_checks() {
    // An ordinary namespace whose payload does not resolve, beside a valid
    // declaration of the same name, in either order.
    let unresolved = "kind: namespace-schema\nnamespace: run\n$schema:\n    count: missing@./nowhere.yaml\n";
    for (file, member) in [("again.yaml", "files[5]"), ("aaa.yaml", "files[5]")] {
        let fixture = Fixture::new();
        fixture.install_bundle("host", &Bundle::acme().with_file(&format!("schemas/{file}"), unresolved));
        let loaded = fixture.load();
        assert!(loaded.profiles.is_empty());
        let duplicates: Vec<(std::path::PathBuf, Option<usize>, Option<String>)> = loaded
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("namespace `run` is also declared by"))
            .map(|diagnostic| (diagnostic.file.clone(), diagnostic.line, diagnostic.member.clone()))
            .collect();
        let mut duplicates = duplicates;
        duplicates.sort();
        let mut expected = vec![
            (fixture.path(&format!("host/schemas/{file}")), Some(2), Some(member.to_string())),
            (fixture.path("host/schemas/run.yaml"), Some(2), Some("files[3]".to_string())),
        ];
        expected.sort();
        assert_eq!(duplicates, expected, "{file}: {:#?}", loaded.diagnostics);
        assert!(
            loaded.diagnostics.iter().any(|diagnostic| diagnostic.message.contains("does not resolve")),
            "{file}: the local refusal stays: {:#?}",
            loaded.diagnostics
        );
    }

    // An extension refused for a pattern key or a root spread, beside a
    // second extension: both roots are refused.
    let header = "kind: namespace-schema\nnamespace: current\nextend: true\n$schema:\n";
    for local in ["    \"<string>\": number\n", "    $extends: widget@./library.yaml\n"] {
        let found = collisions(&[("current.yaml", format!("{header}{local}")), ("telemetry.yaml", second_extension("project_pid", ""))]);
        let roots: Vec<&(String, usize, usize, Collision)> = found.iter().filter(|(.., kind)| *kind == Collision::Root).collect();
        assert_eq!(roots.len(), 2, "{local}: {found:#?}");
    }
}

// ── namespace categories ────────────────────────────────────────────────────

/// The `run` namespace with a `categories:` list.
const CATEGORIZED_RUN: &str = "\
kind: namespace-schema
namespace: run
categories:
    - Pass -> Iteration counters.
    - Spare
$schema:
    count: \"number(category(Pass)) -> The pass.\"
";

/// An event location as `(file, line, column)`.
type EventSite = (String, Option<usize>, Option<usize>);

/// The typed `schema/*` event a category refusal carries, checked against
/// the template it selects: its code, detail, location, and related sites
/// as `(file, line, column)`.
fn category_event(diagnostic: &RegistrationDiagnostic, code: &str, reason: &str) -> (serde_json::Value, EventSite, Vec<EventSite>) {
    attached_category_event(&diagnostic.event, code, reason)
}

/// [`category_event`] of any registration refusal's attachment.
fn attached_category_event(
    attachment: &darkmatter::user_events::catalog::EventAttachment,
    code: &str,
    reason: &str,
) -> (serde_json::Value, EventSite, Vec<EventSite>) {
    use darkmatter::user_events::producer_contracts::check_occurrence;
    let occurrence = attachment.occurrence().unwrap_or_else(|| panic!("a classified event: {attachment:#?}"));
    let facts = occurrence.facts();
    let detail = facts.detail().clone();
    assert_eq!((facts.classification.as_str(), detail["reason"].as_str()), (code, Some(reason)), "{detail:#}");
    check_occurrence("darkmatter.schema_error", occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
    let site = |location: &darkmatter::user_events::EventLocation| {
        (location.file.clone(), location.line.map(std::num::NonZeroUsize::get), location.column.map(std::num::NonZeroUsize::get))
    };
    let location = site(facts.location.as_ref().expect("a located event"));
    (detail, location, facts.related.iter().map(|related| site(&related.location)).collect())
}

fn portable(path: &std::path::Path) -> String {
    biscuit_file::to_forward_slash_string(path)
}

#[test]
fn a_namespace_with_categories_loads_like_one_without() {
    let (_fixture, loaded) = load(&with_run(CATEGORIZED_RUN));
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let global = loaded.profiles[0].globals().global("run").expect("the `run` global");
    assert!(global.member("count").is_some(), "{:?}", global.definition());
    // The list is kept as authored, its positions in `run.yaml`.
    let categories: Vec<_> = global
        .categories()
        .expect("the list is stored")
        .iter()
        .map(|category| (category.name.as_str(), category.description.as_deref(), category.line, category.column))
        .collect();
    assert_eq!(categories, [("Pass", Some("Iteration counters."), 4, 7), ("Spare", None, 5, 7)]);

    // Write, read, write, read: the host record keeps the list.
    use darkmatter::markdown::schemas::catalog::{GlobalCatalog, GlobalCatalogRecord, GlobalRequirement};
    let value = serde_json::to_value(GlobalCatalogRecord::of("acme", loaded.profiles[0].globals())).unwrap();
    assert_eq!(value["globals"][0]["categories"][0]["description"], "Iteration counters.");
    let read = |value: &serde_json::Value| {
        GlobalCatalog::from_host_record(serde_json::from_value(value.clone()).unwrap(), &[GlobalRequirement::shape("run")])
    };
    let catalog = read(&value).expect("accepted");
    assert_eq!(catalog.global("run").and_then(|run| run.categories()), global.categories());
    assert_eq!(serde_json::to_value(GlobalCatalogRecord::of("acme", &catalog)).unwrap(), value);
    // A stored list that no longer names the member's annotation is refused.
    let mut unnamed = value.clone();
    unnamed["globals"][0]["categories"][0]["name"] = serde_json::json!("Other");
    let error = read(&unnamed).expect_err("`count` is annotated `Pass`");
    assert_eq!(error.pointer, "/globals/0/categories", "{error:?}");
}

/// A repeated entry is refused at the second entry, linked to the first, in
/// the host diagnostic and in its typed event alike.
#[test]
fn a_duplicate_category_is_refused_at_the_repeat_and_linked_to_the_first() {
    let text = CATEGORIZED_RUN.replace("    - Spare\n", "    - \" Pass \"\n");
    let (fixture, loaded) = load(&with_run(&text));
    let diagnostic = refused_in_run(&fixture, &loaded);
    assert_eq!((diagnostic.line, diagnostic.column), (Some(5), Some(7)), "{diagnostic:#?}");
    let [related] = diagnostic.related.as_slice() else { panic!("the first entry: {diagnostic:#?}") };
    assert_eq!((related.file.clone(), related.line, related.column), (fixture.path("host/schemas/run.yaml"), Some(4), Some(7)));

    let (detail, location, related) = category_event(diagnostic, "schema/conflict", "duplicate_category");
    assert_eq!((detail["name"].as_str(), detail["property"].as_str()), (Some("Pass"), Some("categories[1]")), "{detail:#}");
    let run = portable(&fixture.path("host/schemas/run.yaml"));
    assert_eq!(location, (run.clone(), Some(5), Some(7)));
    assert_eq!(related, [(run, Some(4), Some(7))]);
}

/// An undeclared annotation a bundled library wrote is refused in that
/// library (the member that wrote it), with the importing namespace's list
/// as the related site; nothing is published.
#[test]
fn an_inherited_undeclared_category_is_refused_in_the_library_that_wrote_it() {
    let library = &LIBRARY.replace("\"number -> The widget's size.\"", "\"number(category(pass)) -> The widget's size.\"");
    let run = "kind: namespace-schema\nnamespace: run\ncategories:\n    - Pass\n$schema:\n    widget: widget@./library.yaml\n";
    let bundle = Bundle::acme()
        .with_member("schemas/library.yaml", library)
        .with_member("schemas/run.yaml", run)
        .with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &catalog_hash_of(&[("schemas/library.yaml", library), ("schemas/run.yaml", run)])));
    let (fixture, loaded) = load(&bundle);
    let diagnostic = refused(&loaded);
    let library_path = fixture.path("host/schemas/library.yaml");
    assert_eq!((&diagnostic.file, diagnostic.member.as_deref()), (&library_path, Some("files[2]")), "{diagnostic:#?}");
    assert_eq!((diagnostic.line, diagnostic.column), (Some(4), Some(23)), "at the annotation: {diagnostic:#?}");
    assert!(diagnostic.message.contains("imported by `files[3]`"), "{}", diagnostic.message);
    let [related] = diagnostic.related.as_slice() else { panic!("the importing list: {diagnostic:#?}") };
    assert_eq!((related.file.clone(), related.line, related.column), (fixture.path("host/schemas/run.yaml"), Some(4), Some(5)));

    let (detail, location, related) = category_event(diagnostic, "schema/unknown", "undeclared_category");
    assert_eq!(
        (detail["category"].as_str(), detail["property"].as_str()),
        (Some("pass"), Some("types.widget.size")),
        "{detail:#}"
    );
    assert!(detail["namespace_file"].as_str().is_some_and(|file| file.ends_with("schemas/run.yaml")), "{detail:#}");
    assert_eq!(location, (portable(&library_path), Some(4), Some(23)));
    assert_eq!(related, [(portable(&fixture.path("host/schemas/run.yaml")), Some(4), Some(5))]);
}

/// The shipped partial that annotates `ctx.cwd` `category(Invocation)`, by
/// its repository-relative virtual path, and where that annotation is:
/// `(line, character column)`, counted here from the partial's own text.
fn shipped_cwd_annotation() -> (&'static str, usize, usize) {
    let text = include_str!("../../../registration/partials/context-variables.yaml");
    let declaration = text.find("    cwd: \"string(generated; category(Invocation))").expect("the `cwd` declaration");
    let start = declaration + text[declaration..].find("category(Invocation)").expect("its annotation");
    let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let line = text[..start].matches('\n').count() + 1;
    ("darkmatter/registration/partials/context-variables.yaml", line, text[line_start..start].chars().count() + 1)
}

/// A namespace listing only `Pass` that imports the shipped `context` type,
/// whose members are annotated with Darkmatter's own categories: `run`, or
/// an extension of `current`. Its `categories:` value is at line 3 (4 for
/// the extension), column 13.
fn shipped_import(extension: bool) -> String {
    let (namespace, member) = if extension { ("current\nextend: true", "acme_snapshot") } else { ("run", "snapshot") };
    format!("kind: namespace-schema\nnamespace: {namespace}\ncategories: [Pass]\n$schema:\n    {member}: context@darkmatter:context-variables\n")
}

/// The refusal of an annotation a shipped partial wrote, for each way a
/// host registers a namespace importing it (installed or compiled in, its
/// own global or an extension of `current`): placed at the annotation by
/// the partial's virtual path, line, and character column, related to the
/// importing namespace's list, and publishing no profile.
#[test]
fn an_undeclared_category_inherited_from_a_shipped_type_is_refused_at_the_shipped_annotation() {
    use darkmatter::config::registration::{load_embedded, md_owned_names};
    use darkmatter::config::registration::bundle::VerifiedSnapshot;
    let (shipped, line, column) = shipped_cwd_annotation();
    for (extension, embedded) in [(false, false), (true, false), (false, true), (true, true)] {
        let case = format!("extension: {extension}, embedded: {embedded}");
        let text = shipped_import(extension);
        let (path, list_line) = if extension { ("schemas/current.yaml", 4) } else { ("schemas/run.yaml", 3) };
        let bundle = if extension { Bundle::acme().with_file(path, &text) } else { with_run(&text) };
        // The one refusal's file, position, related sites, and event, and
        // the importing namespace's file.
        let (file, at, related, event, namespace_file) = if embedded {
            let members: std::collections::BTreeMap<String, std::sync::Arc<[u8]>> =
                bundle.members.iter().map(|(path, text)| (path.clone(), std::sync::Arc::from(text.as_bytes()))).collect();
            let snapshot = VerifiedSnapshot::from_embedded("acme", MANIFEST_NAME, bundle.manifest().as_bytes(), &members)
                .unwrap_or_else(|refusal| panic!("{case}: verifies: {refusal:#?}"));
            let refusals = load_embedded(snapshot, md_owned_names(), &|_| None).expect_err(&case);
            let [refusal] = refusals.as_slice() else { panic!("{case}: one refusal: {refusals:#?}") };
            let related: Vec<_> = refusal.related.iter().map(|site| (portable(&site.file), site.line, site.column)).collect();
            let namespace_file = std::path::Path::new("<acme>").join(path);
            (refusal.file.clone(), (refusal.line, refusal.column), related, refusal.event.clone(), namespace_file)
        } else {
            let (fixture, loaded) = load(&bundle);
            let refusal = refused(&loaded);
            let related: Vec<_> = refusal.related.iter().map(|site| (portable(&site.file), site.line, site.column)).collect();
            (refusal.file.clone(), (refusal.line, refusal.column), related, refusal.event.clone(), fixture.path(&format!("host/{path}")))
        };
        assert_eq!((portable(&file), at), (shipped.to_string(), (Some(line), Some(column))), "{case}");
        assert_eq!(related, [(portable(&namespace_file), Some(list_line), Some(13))], "{case}");

        let (detail, location, related) = attached_category_event(&event, "schema/unknown", "undeclared_category");
        assert_eq!(
            (detail["category"].as_str(), detail["property"].as_str()),
            (Some("Invocation"), Some("types.context.cwd")),
            "{case}: {detail:#}"
        );
        assert_eq!(location, (shipped.to_string(), Some(line), Some(column)), "{case}");
        assert_eq!(related, [(portable(&namespace_file), Some(list_line), Some(13))], "{case}");
    }
}

/// A namespace refused for an undeclared category was read, so it still
/// declares its name in the host's duplicate check.
#[test]
fn a_namespace_refused_for_a_category_still_takes_part_in_duplicate_checks() {
    let undeclared = CATEGORIZED_RUN.replace("category(Pass)", "category(Missing)");
    let fixture = Fixture::new();
    fixture.install_bundle("host", &Bundle::acme().with_file("schemas/again.yaml", &undeclared));
    let loaded = fixture.load();
    assert!(loaded.profiles.is_empty());
    let duplicates = loaded.diagnostics.iter().filter(|diagnostic| diagnostic.message.contains("namespace `run` is also declared by")).count();
    assert_eq!(duplicates, 2, "{:#?}", loaded.diagnostics);
    let category = loaded
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.file == fixture.path("host/schemas/again.yaml") && diagnostic.related.is_empty() && diagnostic.line == Some(7))
        .unwrap_or_else(|| panic!("the annotation's own refusal: {:#?}", loaded.diagnostics));
    category_event(category, "schema/unknown", "undeclared_category");
}

/// An extension of `current` is checked against its own list alone: a name
/// it lists is accepted, a name it does not list is refused at the
/// annotation, before the host's own extension checks.
#[test]
fn a_current_extension_checks_its_members_against_its_own_list() {
    let extension = "kind: namespace-schema\nnamespace: current\nextend: true\ncategories:\n    - Acme\n$schema:\n    acme_pid: number(category(Acme))\n";
    // Nothing imports the library, so only the two namespace files are hashed.
    let hash = catalog_hash_of(&[("schemas/current.yaml", extension), ("schemas/run.yaml", RUN_NAMESPACE)]);
    let bundle = Bundle::acme()
        .with_file("schemas/current.yaml", extension)
        .with_member(LIFECYCLE, &lifecycle_artifact_declaring("acme", &["run"], &hash));
    let (_fixture, loaded) = load(&bundle);
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    assert!(loaded.profiles[0].globals().current_member("acme_pid").is_some());
    // The extension keeps its own list through the host record.
    {
        use darkmatter::markdown::schemas::catalog::{GlobalCatalog, GlobalCatalogRecord, GlobalRequirement};
        let globals = loaded.profiles[0].globals();
        let listed = |catalog: &GlobalCatalog| {
            catalog.current_extension().and_then(|extension| extension.categories()).map(|list| list.iter().map(|c| c.name.clone()).collect::<Vec<_>>())
        };
        assert_eq!(listed(globals), Some(vec!["Acme".to_string()]));
        let mut value = serde_json::to_value(GlobalCatalogRecord::of("acme", globals)).unwrap();
        let again = GlobalCatalog::from_host_record(serde_json::from_value(value.clone()).unwrap(), &[GlobalRequirement::shape("run")]).expect("accepted");
        assert_eq!(listed(&again), listed(globals));
        value["current_extension"]["categories"] = serde_json::json!([]);
        let error = GlobalCatalog::from_host_record(serde_json::from_value(value).unwrap(), &[GlobalRequirement::shape("run")]).expect_err("an empty list");
        assert_eq!(error.pointer, "/current_extension/categories", "{error:?}");
    }

    let refusals = extension_refusals(&extension.replace("category(Acme)", "category(Git)"));
    let [(line, column, message)] = refusals.as_slice() else { panic!("one refusal: {refusals:#?}") };
    assert_eq!((*line, *column), (7, 22), "{message}");
    assert!(message.contains("category `Git`"), "{message}");
}

/// The reserved-root checks are the host's own, whatever the categories:
/// `ctx` can be neither declared nor extended.
#[test]
fn a_categorized_ctx_is_still_refused_as_a_reserved_root() {
    let declared = "kind: namespace-schema\nnamespace: ctx\ncategories:\n    - Git\n$schema:\n    branch: string(category(Git))\n";
    // The artifact is never read: the namespace is refused first.
    let (fixture, loaded) = load(&Bundle::acme().with_member("schemas/run.yaml", declared));
    let diagnostic = refused_in_run(&fixture, &loaded);
    assert_eq!((diagnostic.line, diagnostic.column), (Some(2), Some(12)), "{diagnostic:#?}");
    assert!(diagnostic.message.contains("namespace `ctx` cannot be declared"), "{}", diagnostic.message);

    let extended = declared.replace("namespace: ctx\n", "namespace: ctx\nextend: true\n");
    let (fixture, loaded) = load(&Bundle::acme().with_member("schemas/run.yaml", &extended));
    let diagnostic = refused_in_run(&fixture, &loaded);
    assert!(diagnostic.message.contains("`ctx` cannot be extended"), "{}", diagnostic.message);
}

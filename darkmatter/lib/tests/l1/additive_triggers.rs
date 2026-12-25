//! Additive registered triggers (`registration-mode: additive`): they never
//! select a host, every usable host's matching ones layer below whichever
//! host the document belongs to (`md` included), every higher layer shadows
//! them, and a conflicted host contributes none.

use std::path::PathBuf;
use std::sync::Arc;

use crate::host_fixtures::*;
use darkmatter::config::registration::{HOST_REGISTRATION_CODE, HostSelection, RegisteredHosts};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema, frontmatter_as_json};
use darkmatter::user_events::producer_contracts::check_occurrence;
use simplified_schema::triggers::TriggerSource;

const ACME: &str = "../host/darkmatter-host.yaml";
const BOLT: &str = "../bolt/darkmatter-host.yaml";

/// The shape of Claudine's published `blast-radius` member, with a concrete
/// payload.
const ADDITIVE_TRIGGER: &str = "\
kind: schema-trigger
registration-mode: additive
match:
    - blast-radius: unknown(required)
    - none:
          - blast-radius: null(required)
$schema:
    blast-radius: string[](isolated) -> the code this document describes
";

/// [`ADDITIVE_TRIGGER`] with a template type, as Claudine publishes it.
const TEMPLATE_TRIGGER: &str = "\
kind: schema-trigger
registration-mode: additive
match:
    - blast-radius: unknown(required)
    - none:
          - blast-radius: null(required)
types:
    symbol: \"string(no-coerce; suggest({{ try(get_public_symbols(), []) }}))\"
$schema:
    blast-radius: symbol[](isolated)
";

const MEMBER: &str = "schemas/blast-radius.yaml";

/// A Widget document (the `acme` host's) that also lists `blast-radius`.
const WIDGET_WITH_RADIUS: &str = "---\nwidget:\n  size: 3\ngadget: name\nblast-radius:\n  - src/lib.rs\n---\nBody.\n";

/// Installs `host` in `folder` with the additive member `text`.
fn install_additive(fixture: &Fixture, folder: &str, host: &str, text: &str) {
    fixture.install_bundle(folder, &Bundle::acme_named(host).with_file(MEMBER, text));
}

fn layer_files(effective: &EffectiveSchema) -> Vec<PathBuf> {
    effective
        .layers()
        .triggers
        .iter()
        .map(|source| match source {
            TriggerSource::File(path) => path.clone(),
            other => panic!("a file trigger: {other:?}"),
        })
        .collect()
}

fn problem_paths(effective: &EffectiveSchema, markdown: &Markdown) -> Vec<String> {
    let report = effective.validate(&frontmatter_as_json(markdown));
    let mut paths: Vec<String> = report.problems.iter().map(|problem| problem.path.clone()).collect();
    paths.sort();
    paths
}

/// `relative` written with `text` and judged against `hosts`.
fn judged(fixture: &Fixture, hosts: &Arc<RegisteredHosts>, relative: &str, text: &str) -> (Markdown, DarkmatterSchemas) {
    let (markdown, context) = fixture.document(&fixture.context(), relative, text);
    (markdown, DarkmatterSchemas::new(context).with_registered_hosts(Arc::clone(hosts)))
}

#[test]
fn a_legacy_registration_still_identifies_and_collects_nothing_additive() {
    let fixture = Fixture::new();
    let hosts = fixture.hosts(&[ACME]);
    let (markdown, schemas) = judged(&fixture, &hosts, "work/doc.md", WIDGET_WITH_RADIUS);

    let selected = schemas.registered_selection_for(&markdown);
    assert!(matches!(&selected.selection, HostSelection::Registered(profile) if profile.host() == "acme"), "{:?}", selected.selection);
    assert_eq!(selected.matched, [0, 1]);
    assert!(selected.additive.is_empty());
    assert!(hosts.loaded().profiles[0].triggers().iter().all(|trigger| trigger.identifying.is_some()));
}

/// An `md` document (an `md` skill, say) that writes only `blast-radius`
/// stays an `md` document and is typed by the additive layer.
#[test]
fn an_additive_member_types_an_md_document_without_selecting_its_host() {
    let fixture = Fixture::new();
    install_additive(&fixture, "host", "acme", ADDITIVE_TRIGGER);
    let hosts = fixture.hosts(&[ACME]);
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
    let member = fixture.path("host/schemas/blast-radius.yaml");

    let (markdown, schemas) = judged(&fixture, &hosts, "work/skill.md", "---\nname: skill\nblast-radius:\n  - src/lib.rs\n---\n");
    let selected = schemas.registered_selection_for(&markdown);
    assert!(matches!(selected.selection, HostSelection::Md), "{:?}", selected.selection);
    assert_eq!(selected.additive.iter().map(|member| member.trigger().bundle_path.as_str()).collect::<Vec<_>>(), [MEMBER]);
    assert!(selected.additive[0].trigger().identifying.is_none());
    let effective = schemas.effective_for(&markdown).unwrap().expect("the additive layer applies");
    assert_eq!(layer_files(&effective), [member]);
    assert_eq!(effective.layers().additive, 1);
    assert!(effective.layers().registered.is_none(), "an additive layer names no host");
    assert!(problem_paths(&effective, &markdown).is_empty());
    assert!(schemas.isolated_keys_for(&markdown).contains("blast-radius"));

    // A non-null value of the wrong type is judged by the layer.
    let (markdown, schemas) = judged(&fixture, &hosts, "work/wrong.md", "---\nblast-radius: 3\n---\n");
    let effective = schemas.effective_for(&markdown).unwrap().expect("the additive layer applies");
    assert_eq!(problem_paths(&effective, &markdown), ["/blast-radius"]);

    // `null` alone does not match, so nothing applies.
    let (markdown, schemas) = judged(&fixture, &hosts, "work/null.md", "---\nblast-radius: null\n---\n");
    assert!(schemas.registered_selection_for(&markdown).additive.is_empty());
    assert!(schemas.effective_for(&markdown).unwrap().is_none());
}

#[test]
fn a_second_host_s_additive_layer_sits_below_the_selected_host() {
    let fixture = Fixture::new();
    install_additive(&fixture, "bolt", "bolt", ADDITIVE_TRIGGER);
    let hosts = fixture.hosts(&[ACME, BOLT]);
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
    let (markdown, schemas) = judged(&fixture, &hosts, "work/doc.md", "---\nwidget:\n  size: 3\nblast-radius: [{a: 1}]\n---\n");

    // Both hosts' widget triggers identify the document.
    let selected = schemas.registered_selection_for(&markdown);
    assert!(matches!(&selected.selection, HostSelection::Ambiguous(hosts) if hosts == &["acme", "bolt"]), "{:?}", selected.selection);
    assert_eq!(selected.additive.len(), 1, "an ambiguous selection keeps the additive layer");
    let effective = schemas.effective_for(&markdown).unwrap().expect("the additive layer applies");
    assert_eq!(layer_files(&effective), [fixture.path("bolt/schemas/blast-radius.yaml")]);
    assert_eq!(problem_paths(&effective, &markdown), ["/blast-radius/0"]);
}

#[test]
fn an_additive_layer_is_the_lowest_under_a_selected_host() {
    let fixture = Fixture::new();
    // `bolt` registers only its additive member, so `acme` alone identifies.
    let bolt = Bundle::acme_named("bolt").without_file("schemas/widget.yaml").without_file("schemas/gadget.yaml").with_file(MEMBER, ADDITIVE_TRIGGER);
    fixture.install_bundle("bolt", &bolt);
    let hosts = fixture.hosts(&[ACME, BOLT]);
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
    let (markdown, schemas) = judged(&fixture, &hosts, "work/doc.md", WIDGET_WITH_RADIUS);

    let selected = schemas.registered_selection_for(&markdown);
    assert!(matches!(&selected.selection, HostSelection::Registered(profile) if profile.host() == "acme"), "{:?}", selected.selection);
    assert_eq!(selected.additive.len(), 1);
    assert_eq!(selected.additive[0].profile.host(), "bolt");
    let effective = schemas.effective_for(&markdown).unwrap().expect("a schema applies");
    assert_eq!(
        layer_files(&effective),
        [fixture.path("bolt/schemas/blast-radius.yaml"), fixture.path("host/schemas/gadget.yaml"), fixture.path("host/schemas/widget.yaml")]
    );
    assert_eq!(effective.layers().additive, 1);
    let registered = effective.layers().registered.as_ref().expect("acme layered");
    assert_eq!(registered.host, "acme");
    assert_eq!(registered.triggers, [fixture.path("host/schemas/gadget.yaml"), fixture.path("host/schemas/widget.yaml")]);
    assert!(problem_paths(&effective, &markdown).is_empty());
}

#[test]
fn a_local_or_inline_schema_shadows_the_additive_layer() {
    let fixture = Fixture::new();
    install_additive(&fixture, "host", "acme", ADDITIVE_TRIGGER);
    let hosts = fixture.hosts(&[ACME]);

    // The document's own `$schema` wins.
    let (markdown, schemas) = judged(&fixture, &hosts, "work/inline.md", "---\n$schema:\n  blast-radius: number\nblast-radius: 3\n---\n");
    let effective = schemas.effective_for(&markdown).unwrap().expect("a schema applies");
    assert_eq!(effective.layers().additive, 1);
    assert!(problem_paths(&effective, &markdown).is_empty(), "the document's `number` wins");

    // So does a schema-root trigger.
    fixture.write(
        "work/schemas/radius.yaml",
        "kind: schema-trigger\nmatch:\n    blast-radius: unknown(required)\n$schema:\n    blast-radius: number\n",
    );
    let (markdown, context) = fixture.document(&fixture.repository(None), "work/local.md", "---\nblast-radius: 3\n---\n");
    let schemas = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap().with_registered_hosts(Arc::clone(&hosts));
    let effective = schemas.effective_for(&markdown).unwrap().expect("a schema applies");
    assert_eq!(layer_files(&effective), [fixture.path("host/schemas/blast-radius.yaml"), fixture.path("work/schemas/radius.yaml")]);
    assert!(problem_paths(&effective, &markdown).is_empty(), "the root trigger's `number` wins");
}

/// A higher layer's declaration is discarded before the additive slot is
/// evaluated, so its read is never listed.
#[test]
fn a_shadowed_additive_slot_is_never_listed() {
    let fixture = Fixture::new();
    install_additive(&fixture, "host", "acme", TEMPLATE_TRIGGER);
    let hosts = fixture.hosts(&[ACME]);
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());

    let (markdown, schemas) = judged(&fixture, &hosts, "work/open.md", "---\nblast-radius: [a]\n---\n");
    assert_eq!(schemas.pending_templates_for(&markdown).len(), 1, "the additive slot is pending");
    assert!(schemas.isolated_keys_for(&markdown).contains("blast-radius"));

    let (markdown, schemas) =
        judged(&fixture, &hosts, "work/shadowed.md", "---\n$schema:\n  blast-radius: string[]\nblast-radius: [a]\n---\n");
    assert!(schemas.pending_templates_for(&markdown).is_empty(), "the document's declaration discards the slot");
}

/// Where nothing evaluates the member's `suggest(...)` slot (no slot
/// session), the entry is an ordinary string: the document is judged, never
/// stopped as unresolved.
#[test]
fn an_unresolved_additive_suggestion_is_an_ordinary_string() {
    let fixture = Fixture::new();
    install_additive(&fixture, "host", "acme", TEMPLATE_TRIGGER);
    let hosts = fixture.hosts(&[ACME]);

    let (markdown, schemas) = judged(&fixture, &hosts, "work/open.md", "---\nblast-radius: [a]\n---\n");
    let effective = schemas.effective_for(&markdown).expect("no unresolved slot stops it").expect("a schema");
    assert!(!effective.json_schema.to_string().contains("x-darkmatter-suggest"), "nothing is suggested");
    assert_eq!(effective.layers().withheld, 1, "its suggestions are withheld, so an editor knows to refresh");
    assert!(problem_paths(&effective, &markdown).is_empty());
    assert!(schemas.validate(&markdown).unwrap().valid);

    let (markdown, schemas) = judged(&fixture, &hosts, "work/wrong.md", "---\nblast-radius: [3]\n---\n");
    assert_eq!(problem_paths(&schemas.effective_for(&markdown).unwrap().unwrap(), &markdown), ["/blast-radius/0"]);
}

#[test]
fn a_conflicted_host_contributes_no_additive_member() {
    let fixture = Fixture::new();
    install_additive(&fixture, "host", "acme", ADDITIVE_TRIGGER);
    install_additive(&fixture, "other", "acme", ADDITIVE_TRIGGER);
    fixture.write("other/darkmatter-host.yaml", &fixture.manifest_text("other").replace("version: 1.2.0", "version: 1.3.0"));
    let hosts = fixture.hosts(&[ACME, "../other/darkmatter-host.yaml"]);
    assert!(!hosts.diagnostics().is_empty(), "the claims conflict");
    let (markdown, schemas) = judged(&fixture, &hosts, "work/skill.md", "---\nblast-radius: [a]\n---\n");

    assert!(schemas.registered_selection_for(&markdown).additive.is_empty());
    assert!(schemas.effective_for(&markdown).unwrap().is_none());
}

#[test]
fn an_additive_member_also_visible_as_a_root_trigger_layers_once() {
    let fixture = Fixture::new();
    // Installed at the repository root, so its `schemas/` is a schema root.
    install_additive(&fixture, "work", "acme", ADDITIVE_TRIGGER);
    let hosts = fixture.hosts(&["../work/darkmatter-host.yaml"]);
    let (markdown, context) = fixture.document(&fixture.repository(None), "work/doc.md", "---\nblast-radius: [a]\n---\n");
    let schemas = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap().with_registered_hosts(hosts);

    let effective = schemas.effective_for(&markdown).unwrap().expect("a schema applies");
    assert_eq!(layer_files(&effective), [fixture.path("work/schemas/blast-radius.yaml")]);
    assert_eq!(effective.layers().additive, 1, "kept as the registered occurrence");
}

/// Pure schema-root discovery reads an additive envelope as an ordinary
/// trigger: it layers its payload and names no host.
#[test]
fn a_root_additive_trigger_is_an_ordinary_layer() {
    let fixture = Fixture::new();
    fixture.write("work/schemas/blast-radius.yaml", ADDITIVE_TRIGGER);
    let (markdown, context) = fixture.document(&fixture.repository(None), "work/doc.md", "---\nblast-radius: 3\n---\n");
    let schemas = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap();

    let effective = schemas.effective_for(&markdown).unwrap().expect("a schema applies");
    assert_eq!(layer_files(&effective), [fixture.path("work/schemas/blast-radius.yaml")]);
    assert_eq!(effective.layers().additive, 0);
    assert_eq!(problem_paths(&effective, &markdown), ["/blast-radius"]);
}

#[test]
fn an_additive_member_may_not_type_a_key_md_owns() {
    let fixture = Fixture::new();
    let owned = ADDITIVE_TRIGGER.replace("    blast-radius: string[](isolated) -> the code this document describes\n", "    title: number\n");
    install_additive(&fixture, "host", "acme", &owned);
    let loaded = fixture.load();
    let [diagnostic] = loaded.diagnostics.as_slice() else { panic!("one refusal: {:#?}", loaded.diagnostics) };
    assert_eq!(diagnostic.code, HOST_REGISTRATION_CODE);
    assert_eq!(diagnostic.file, fixture.path("host/schemas/blast-radius.yaml"));
    assert_eq!(diagnostic.line, Some(8), "at the owned key: {diagnostic:#?}");
    let occurrence = diagnostic.event.occurrence().expect("a classified occurrence");
    let detail = occurrence.facts().detail();
    assert_eq!(occurrence.facts().classification.as_str(), "integration/malformed");
    assert_eq!((detail["reason"].as_str(), detail["owned_key"].as_str()), (Some("additive_owned_key"), Some("title")), "{detail:#}");
    check_occurrence("darkmatter.registration", occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    assert!(occurrence.finished().message().contains("`title`"), "{}", occurrence.finished().message());
}

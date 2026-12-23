//! Claudine's additive `blast-radius` member, through the installed
//! registration and the registration compiled into this build: it loads as
//! an additive trigger, never selects Claudine, and is collected for an `md`
//! document and a Claudine prompt alike.
//!
//! The installed bundle is published into a temporary home; nothing is read
//! from the process or the checkout.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use biscuit_file::{FileResolutionContext, canonicalize_simplified};
use claudine::composition::inventory::{MemberKind, member};
use claudine::composition::registration::{MANIFEST_REFERENCE, RegistrationInventory, publish};
use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
use darkmatter::config::registration::{HostSelection, RegisteredHosts, Selected};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
use darkmatter::markdown::schemas::DarkmatterSchemas;

const MEMBER: &str = "schemas/blast-radius.yaml";
const SKILL: &str = "---\nname: review\nblast-radius:\n  - src/lib.rs\n---\nBody\n";
const PROMPT: &str = "---\nprompt: Fix the bug.\nblast-radius:\n  - src/lib.rs\n---\nBody\n";

struct Home {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Home {
    fn published() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = canonicalize_simplified(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("work")).unwrap();
        publish(&root.join("home"), RegistrationInventory::claudine()).expect("the inventory publishes");
        std::fs::write(root.join("home/.darkmatter.yaml"), format!("register:\n  - {MANIFEST_REFERENCE}\n")).unwrap();
        Self { _dir: dir, root }
    }

    fn context(&self) -> FileResolutionContext {
        let snapshot = RequestSnapshot::new(self.root.join("work")).with_home(Some(self.root.join("home"))).with_env(HashMap::new());
        build_resolution_context(&snapshot).unwrap()
    }

    fn hosts(&self) -> Arc<RegisteredHosts> {
        let context = self.context();
        let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
        let hosts = RegisteredHosts::load(&snapshot, &context);
        assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
        Arc::new(hosts)
    }

    /// `text` written as `work/{name}`, with the schemas judging it.
    fn document(&self, hosts: &Arc<RegisteredHosts>, name: &str, text: &str) -> (Markdown, DarkmatterSchemas) {
        let path = self.root.join("work").join(name);
        std::fs::write(&path, text).unwrap();
        let schemas = DarkmatterSchemas::new(self.context().for_source(&path)).with_registered_hosts(Arc::clone(hosts));
        (Markdown::try_from(path.as_path()).unwrap(), schemas)
    }
}

fn additive_paths(selected: &Selected) -> Vec<String> {
    selected.additive.iter().map(|member| member.trigger().bundle_path.clone()).collect()
}

/// The member is in the compiled inventory, and loads additive in a profile.
fn assert_loaded_additive(hosts: &RegisteredHosts) {
    let profile = &hosts.loaded().profiles[0];
    let trigger = profile.triggers().iter().find(|trigger| trigger.bundle_path == MEMBER).expect("the member loads");
    assert!(trigger.is_additive() && trigger.identifying.is_none());
}

#[test]
fn the_inventory_includes_the_additive_member() {
    let listed = member("blast-radius.yaml").expect("an inventory member");
    assert_eq!(listed.kind, MemberKind::Trigger);
    assert!(RegistrationInventory::claudine().file(MEMBER).is_some(), "published with the inventory");
}

#[test]
fn the_installed_member_types_an_md_skill_and_a_claudine_prompt() {
    let home = Home::published();
    let hosts = home.hosts();
    assert_loaded_additive(&hosts);

    let (skill, schemas) = home.document(&hosts, "skill.md", SKILL);
    let selected = schemas.registered_selection_for(&skill);
    assert!(matches!(selected.selection, HostSelection::Md), "a `blast-radius`-only document stays `md`: {:?}", selected.selection);
    assert_eq!(additive_paths(&selected), [MEMBER]);
    assert_eq!(schemas.pending_templates_for(&skill).len(), 1, "the suggestion slot is pending");
    assert!(schemas.isolated_keys_for(&skill).contains("blast-radius"));

    let (prompt, schemas) = home.document(&hosts, "prompt.md", PROMPT);
    let selected = schemas.registered_selection_for(&prompt);
    assert!(matches!(&selected.selection, HostSelection::Registered(profile) if profile.host() == "claudine"), "{:?}", selected.selection);
    assert!(selected.matched_triggers().all(|trigger| trigger.bundle_path != MEMBER), "the member identifies nothing");
    assert_eq!(additive_paths(&selected), [MEMBER]);

    let (null, schemas) = home.document(&hosts, "null.md", "---\nblast-radius: null\n---\n");
    assert!(schemas.registered_selection_for(&null).additive.is_empty(), "`null` alone does not match");
}

#[test]
fn the_compiled_member_types_an_md_skill_and_a_claudine_prompt() {
    let hosts = claudine::composition::schema::bundle::claudine_hosts();
    assert_loaded_additive(hosts);
    let home = Home::published();

    let (skill, schemas) = home.document(hosts, "skill.md", SKILL);
    let selected = schemas.registered_selection_for(&skill);
    assert!(matches!(selected.selection, HostSelection::Md), "{:?}", selected.selection);
    assert_eq!(additive_paths(&selected), [MEMBER]);
    assert_eq!(schemas.pending_templates_for(&skill).len(), 1);

    let (prompt, schemas) = home.document(hosts, "prompt.md", PROMPT);
    let selected = schemas.registered_selection_for(&prompt);
    assert!(matches!(&selected.selection, HostSelection::Registered(profile) if profile.host() == "claudine"), "{:?}", selected.selection);
    assert_eq!(additive_paths(&selected), [MEMBER]);
}

/// A prompt holding `blast-radius` through Claudine's in-process launch
/// paths, which judge it with the compiled registration: the pre-launch
/// check with no slot session, and the direct and inline preparations. The
/// member's suggestion slot never stops a document: where nothing evaluates
/// it, the entry is an ordinary string.
#[test]
fn a_blast_radius_prompt_passes_the_embedded_launch_checks_without_a_slot_session() {
    use claudine::composition::{
        PrepareOptions, SchemaUse, TriggerFindings, pre_validate_schema_for_mode, prepare_direct_with_schema,
        prepare_inline_with_schema, resolve_composition_source_in_context,
    };
    let home = Home::published();
    let context = home.context();
    let path = home.root.join("work/prompt.md");
    std::fs::write(&path, PROMPT).unwrap();
    let source = resolve_composition_source_in_context(path.to_str().unwrap(), &context).unwrap();

    pre_validate_schema_for_mode(&source, None, None, &context, SchemaUse::Prompt, &TriggerFindings::default(), None)
        .unwrap_or_else(|error| panic!("the pre-launch check passes: {error:?}"));
    prepare_direct_with_schema(&source, PrepareOptions::new(context.clone()))
        .unwrap_or_else(|error| panic!("a direct preparation passes: {error:?}"));
    prepare_inline_with_schema(&source, PrepareOptions::new(context.clone()))
        .unwrap_or_else(|error| panic!("an inline preparation passes: {error:?}"));

    let hosts = claudine::composition::schema::bundle::claudine_hosts();
    let (prompt, schemas) = home.document(hosts, "prompt.md", PROMPT);
    let report = schemas.validate(&prompt).unwrap_or_else(|error| panic!("a sessionless validation prepares: {error:?}"));
    assert!(report.valid, "{:?}", report.problems);
    let (wrong, schemas) = home.document(hosts, "wrong.md", "---\nprompt: hi\nblast-radius: 3\n---\nBody\n");
    assert!(!schemas.validate(&wrong).unwrap().valid, "the type still judges a wrong value");
}

/// A document whose only Claudine-related key is `blast-radius`, through
/// the same embedded launch checks: it passes, its `blast-radius` is typed
/// by the additive member and judged by the launch, and its host stays
/// `md`, because the member owns no key. The prompt beside it keeps
/// Claudine as its host, and its `prompt` (not its `blast-radius`) is a
/// Claudine control.
#[test]
fn a_blast_radius_only_document_passes_the_embedded_checks_and_keeps_its_host() {
    use claudine::composition::{
        PrepareOptions, SchemaUse, TriggerFindings, is_launch_control, pre_validate_schema_for_mode,
        prepare_direct_with_schema, resolve_composition_source_in_context,
    };
    use claudine::composition::schema::bundle::CLAUDINE_SCHEMA_BUNDLE_NAME;
    use simplified_schema::triggers::{TriggerOrigin as _, TriggerSource};

    let home = Home::published();
    let context = home.context();
    let prepare = |name: &str, text: &str| {
        let path = home.root.join("work").join(name);
        std::fs::write(&path, text).unwrap();
        let source = resolve_composition_source_in_context(path.to_str().unwrap(), &context).unwrap();
        pre_validate_schema_for_mode(&source, None, None, &context, SchemaUse::Prompt, &TriggerFindings::default(), None)
            .unwrap_or_else(|error| panic!("{name}: the pre-launch check passes: {error:?}"));
        prepare_direct_with_schema(&source, PrepareOptions::new(context.clone()))
            .unwrap_or_else(|error| panic!("{name}: a direct preparation passes: {error:?}"))
    };
    let member = Some(TriggerSource::Embedded { bundle: CLAUDINE_SCHEMA_BUNDLE_NAME.to_owned(), name: MEMBER.to_owned() });

    let skill = prepare("skill.md", SKILL);
    let launch = skill.launch_schema.as_ref().expect("the launch retains the schema that judged it");
    assert_eq!(launch.effective.origins["blast-radius"].trigger_source(), member, "the additive member types the key");
    assert!(!is_launch_control(&skill, "blast-radius"), "the member owns no key");
    let hosts = claudine::composition::schema::bundle::claudine_hosts();
    let (document, schemas) = home.document(hosts, "skill.md", SKILL);
    assert!(matches!(schemas.registered_selection_for(&document).selection, HostSelection::Md), "the host stays `md`");

    let prompt = prepare("prompt.md", PROMPT);
    assert!(is_launch_control(&prompt, "prompt"), "Claudine owns the prompt's `prompt`");
    assert!(!is_launch_control(&prompt, "blast-radius"), "and not its `blast-radius`");
    let (document, schemas) = home.document(hosts, "prompt.md", PROMPT);
    let selected = schemas.registered_selection_for(&document);
    assert!(matches!(&selected.selection, HostSelection::Registered(profile) if profile.host() == "claudine"), "{:?}", selected.selection);
}

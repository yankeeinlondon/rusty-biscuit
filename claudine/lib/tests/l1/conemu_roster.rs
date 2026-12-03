//! The ConEmu research document reads the terminal roster as rendered rows
//! (`2026-11-26-list-documents`, Phase 6 "Prove roster composition").
//!
//! Claudine's format 4 inventory is published into an isolated home and
//! registered there, as `claudine registrations publish` installs it, and
//! the real ConEmu document and the real roster are copied into a temporary
//! repository at their checkout paths. The document's `apps` prompt branch is
//! composed the way an inline run generates it (the frontmatter `prompt` as
//! the body), under the sequence overlay of its `apps` step, with the two
//! research results a caller supplies. No provider, shell, or network is
//! used. A last case composes through Claudine's own options, with nothing
//! installed: its compiled registration supplies the list kind.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use biscuit_file::{FileResolutionContext, canonicalize_simplified};
use claudine::composition::registration::{MANIFEST_REFERENCE, RegistrationInventory, publish};
use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
use darkmatter::config::registration::RegisteredHosts;
use darkmatter::markdown::{Markdown, MarkdownError};
use darkmatter::markdown::compose::expression::{Availability, BindingView, HostGlobals, RuntimeBinding, ScopeId};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, RequestSnapshot};
use serde_json::{Value, json};

const CONEMU: &str = "biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md";
const ROSTER: &str = "biscuit-terminal/docs/terminal-apps.yaml";

/// `{dir}/home` holds the published registration; `{dir}/repo` is a Git
/// repository holding copies of the ConEmu document and the roster.
///
/// Each test reads the real documents itself and passes their text in: CI
/// schedules a test by the repository files its own body reads, so a read in
/// this constructor would make a roster edit run the whole test binary.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(inventory: &RegistrationInventory, conemu: &str, roster: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = canonicalize_simplified(dir.path()).unwrap();
        let fixture = Self { _dir: dir, root };
        std::fs::create_dir_all(fixture.home()).unwrap();
        let git = fixture.repo().join(".git");
        std::fs::create_dir_all(git.join("objects")).unwrap();
        std::fs::create_dir_all(git.join("refs/heads")).unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(git.join("config"), "[core]\nrepositoryformatversion = 0\nbare = false\n").unwrap();
        fixture.write(CONEMU, conemu);
        fixture.write(ROSTER, roster);
        publish(&fixture.home(), inventory).expect("the inventory publishes");
        std::fs::write(fixture.home().join(".darkmatter.yaml"), format!("register:\n  - {MANIFEST_REFERENCE}\n")).unwrap();
        fixture
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn repo(&self) -> PathBuf {
        self.root.join("repo")
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.repo().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn snapshot(&self) -> RequestSnapshot {
        RequestSnapshot::new(self.repo()).with_home(Some(self.home())).with_env(HashMap::new())
    }

    /// The registrations this home installs, as `md` and DMLS load them. They
    /// are the user's, so they load in a context outside the repository (whose
    /// configuration would need a captured committed tree).
    fn hosts(&self) -> Arc<RegisteredHosts> {
        let context = FileResolutionContext::from_snapshot(self.home(), Some(self.home()), HashMap::new());
        let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
        let hosts = RegisteredHosts::load(&snapshot, &context);
        assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
        Arc::new(hosts)
    }

    /// Composes the ConEmu document's prompt as the body of the `step`
    /// position of its sequence, with the caller's research results.
    fn compose_step(&self, step: &str) -> Result<Markdown, MarkdownError> {
        self.compose_step_from(step, ComposeOptions::new().with_registered_hosts(self.hosts()))
    }

    /// As [`Self::compose_step`], from `options` instead of `md`'s installed
    /// registrations.
    fn compose_step_from(&self, step: &str, options: ComposeOptions) -> Result<Markdown, MarkdownError> {
        let path = self.repo().join(CONEMU);
        let source = Markdown::try_from(path.as_path()).expect("the document loads");
        let Some(Value::String(prompt)) = source.frontmatter().as_map().get("prompt").cloned() else {
            panic!("the document has a string `prompt`")
        };
        let document = Markdown::with_frontmatter(source.frontmatter().clone(), prompt);
        let options = options
            .with_source_file(&path)
            .with_host_globals(sequence_overlay(step))
            .with_data_overrides(json!({ "description": "ConEmu OSC 9 subcommands", "apps-supporting": [] }));
        let request = ComposeRequest::prepare(options, &self.snapshot()).expect("a request");
        document.compose_with_warnings(&request).map(|(composed, _)| composed).map_err(|failure| failure.error)
    }
}

/// The `seq` overlay Claudine binds for step `name` of the two-step
/// `research`/`apps` sequence.
fn sequence_overlay(name: &str) -> HostGlobals {
    let index = if name == "research" { 1 } else { 2 };
    let view = BindingView::builder(ScopeId::new("test.sequence"))
        .declare("seq", "The step's sequence values.", Availability::Available)
        .build()
        .unwrap();
    let seq = json!({
        "name": name, "id": name, "index": index, "count": 2,
        "is_first": index == 1, "is_last": index == 2, "outputs": [],
    });
    HostGlobals::associate(Arc::new(view), [("seq".to_string(), RuntimeBinding::eager(seq))]).unwrap()
}

/// The roster row named `name`, as the composed `apps` holds it.
fn row<'a>(apps: &'a [Value], name: &str) -> &'a Value {
    apps.iter().find(|row| row["name"] == json!(name)).unwrap_or_else(|| panic!("`{name}` is a roster row: {apps:#?}"))
}

/// The authored entry named `name` in `roster`.
fn authored(roster: &str, name: &str) -> Value {
    authored_rows(roster).into_iter().find(|row| row["name"] == json!(name)).expect("an authored row")
}

/// The rendered rows carry the template's and the generated keys beside the
/// roster's own, and `apps` admits them; the map lists every row with its
/// URL.
#[test]
fn the_apps_step_lists_rendered_roster_rows() {
    let roster = include_str!("../../../../biscuit-terminal/docs/terminal-apps.yaml");
    let fixture = Fixture::new(RegistrationInventory::claudine_lists(), include_str!("../../../../biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md"), roster);

    let composed = fixture.compose_step("apps").unwrap_or_else(|error| panic!("{error}"));

    let apps = composed.frontmatter().as_map().get("apps").and_then(Value::as_array).cloned().expect("`apps` holds rows");
    assert_eq!(apps.len(), authored_rows(roster).len(), "one row per roster entry");
    let wezterm = row(&apps, "Wezterm");
    assert_eq!(wezterm["url"], json!("https://wezterm.org/"));
    assert_eq!(wezterm["os"], json!(["linux", "macos", "windows", "freebsd", "netbsd"]));
    assert_eq!((&wezterm["intro"], &wezterm["id"], &wezterm["index"]), (&json!("Wezterm (https://wezterm.org/)"), &json!("wezterm"), &json!(1)));
    // The roster's ordered defaults: `file` reads the `slug` filled before
    // it, and `dasherize` keeps a word whole across a case change.
    assert_eq!((&wezterm["slug"], &wezterm["file"]), (&json!("wezterm"), &json!("wezterm.md")));
    let iterm = row(&apps, "iTerm2");
    assert_eq!((&iterm["slug"], &iterm["file"], &iterm["id"]), (&json!("iterm2"), &json!("iterm2.md"), &json!("iterm2")));
    let conemu = row(&apps, "ConEmu");
    let expected = authored(roster, "ConEmu");
    assert_eq!((&conemu["url"], &conemu["os"]), (&expected["url"], &expected["os"]));

    let body = composed.content();
    assert!(body.contains("- Wezterm (https://wezterm.org/)\n"), "{body}");
    assert!(body.contains(&format!("- ConEmu ({})\n", expected["url"].as_str().unwrap())), "{body}");
    assert!(!body.contains("Your task is to research this informal standard"), "only the `apps` branch: {body}");
}

/// `url` is optional in the roster's `$state`: a row without one is listed
/// by name alone.
#[test]
fn a_roster_row_without_a_url_is_listed_by_name() {
    let roster = include_str!("../../../../biscuit-terminal/docs/terminal-apps.yaml");
    let fixture = Fixture::new(RegistrationInventory::claudine_lists(), include_str!("../../../../biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md"), roster);
    fixture.write(ROSTER, &roster.replacen("      url: \"https://wezterm.org/\"\n", "", 1));

    let composed = fixture.compose_step("apps").unwrap_or_else(|error| panic!("{error}"));

    let body = composed.content();
    assert!(body.contains("- Wezterm\n"), "{body}");
    assert!(body.contains("- Ghostty (https://ghostty.org/)\n"), "{body}");
}

#[test]
fn the_research_step_omits_the_roster_list() {
    let fixture = Fixture::new(RegistrationInventory::claudine_lists(), include_str!("../../../../biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md"), include_str!("../../../../biscuit-terminal/docs/terminal-apps.yaml"));

    let composed = fixture.compose_step("research").unwrap_or_else(|error| panic!("{error}"));

    let body = composed.content();
    assert!(body.contains("Your task is to research this informal standard"), "{body}");
    assert!(!body.contains("- Wezterm"), "the roster is the `apps` branch's: {body}");
}

/// The control: a format 3 registration declares no list kind, so the roster
/// is its authored mapping, which the `apps` array refuses.
#[test]
fn under_a_format_3_registration_apps_refuses_the_roster_mapping() {
    let fixture = Fixture::new(RegistrationInventory::claudine(), include_str!("../../../../biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md"), include_str!("../../../../biscuit-terminal/docs/terminal-apps.yaml"));

    let error = fixture.compose_step("apps").expect_err("the mapping is not a list of rows");

    let MarkdownError::SchemaValidationFailed { problems, .. } = &error else { panic!("a schema refusal: {error:?}") };
    assert!(problems.iter().any(|problem| problem.path == "/apps"), "{problems:#?}");
}

/// A Claudine composition renders the roster through its compiled
/// registration, even where only a format 3 bundle is installed.
#[test]
fn claudine_compositions_render_the_roster_from_the_compiled_registration() {
    let roster = include_str!("../../../../biscuit-terminal/docs/terminal-apps.yaml");
    let fixture = Fixture::new(RegistrationInventory::claudine(), include_str!("../../../../biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md"), roster);
    let context = ComposeContext::capture_for_content(&fixture.repo(), "");

    let composed = fixture
        .compose_step_from("apps", claudine::composition::compose_options_with_context(context))
        .unwrap_or_else(|error| panic!("{error}"));

    let apps = composed.frontmatter().as_map().get("apps").and_then(Value::as_array).cloned().expect("`apps` holds rows");
    assert_eq!(row(&apps, "ConEmu")["os"], authored(roster, "ConEmu")["os"]);
    assert!(composed.content().contains("- Wezterm (https://wezterm.org/)\n"), "{}", composed.content());
}

/// The rows `roster` authors.
fn authored_rows(roster: &str) -> Vec<Value> {
    let roster: Value = serde_yaml_ng::from_str(roster).unwrap();
    roster["sequence"].as_array().cloned().expect("authored rows")
}

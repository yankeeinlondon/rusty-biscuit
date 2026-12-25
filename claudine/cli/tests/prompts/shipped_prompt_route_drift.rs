//! The terminal and logging tests use the plan without audio or shell actions.
//! Review changes to the live prompt before refreshing the fixture and pin.

use darkmatter::markdown::Markdown;
use darkmatter::markdown::hash::{MdHashKind, MdHashOptions};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const SHIPPED_PLAN: &str = "prompts/_implement/implement-plan.md";

const LOAD_BEARING_PLAN_KEYS: &[&str] = &[
    "$schema",
    "plan",
    "phase",
    "total-phases",
    "spec",
    "area",
    "initialize",
    "loop",
];

fn repo_root() -> PathBuf {
    // The manifest directory is `<repo>/claudine/cli`.
    biscuit_test_harness::manifest_dir!()
        .ancestors()
        .nth(2)
        .expect("repository root is two levels above claudine/cli")
        .to_path_buf()
}

fn fixture_dir() -> PathBuf {
    biscuit_test_harness::manifest_dir!().join("tests/fixtures/shipped_implement_route")
}

fn hashes_file() -> PathBuf {
    fixture_dir().join("shipped-hashes.json")
}

fn read_doc(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("shipped prompt {} is unreadable: {e}", path.display()))
}

/// The Darkmatter `Simple` hash — the `md hash` default — rendered as
/// `"{frontmatter}-{body}"`.
fn simple_hash(source: &str) -> String {
    let markdown: Markdown = source.into();
    markdown
        .compute_hash(MdHashKind::Simple, &MdHashOptions::default())
        .flat_string()
        .expect("Simple hash always flattens")
}

fn current_hashes() -> BTreeMap<String, String> {
    let root = repo_root();
    [SHIPPED_PLAN]
        .iter()
        .map(|rel| {
            let hash = simple_hash(&read_doc(&root.join(rel)));
            ((*rel).to_string(), hash)
        })
        .collect()
}

/// A shipped prompt changed without its Level 2 fixture being re-derived.
///
/// This is intentionally a *review* gate, not a correctness assertion: the hash
/// carries no meaning beyond "the bytes we last looked at". When it fires, diff
/// the shipped file, decide whether the fixture needs the same edit, apply it,
/// then refresh the pin.
#[test]
fn shipped_implement_prompts_have_not_drifted_from_their_fixture() {
    let current = current_hashes();

    if std::env::var_os("CLAUDINE_UPDATE_SHIPPED_PROMPT_HASHES").is_some() {
        let rendered =
            serde_json::to_string_pretty(&current).expect("hash map serializes") + "\n";
        fs::write(hashes_file(), rendered).expect("write refreshed hashes");
        return;
    }

    let recorded: BTreeMap<String, String> = serde_json::from_str(&read_doc(&hashes_file()))
        .expect("committed shipped-hashes.json is valid JSON");

    assert_eq!(
        current,
        recorded,
        "Review changes to {SHIPPED_PLAN}, update the plan fixture without audio or shell \
         actions, then refresh the pin with CLAUDINE_UPDATE_SHIPPED_PROMPT_HASHES=1 \
         just test-prompts shipped_prompt_route_drift"
    );
}

/// The fixture's deliberate delta must never reach the schema or the loop.
///
/// The hash guard above catches *any* shipped edit, but it can be refreshed
/// without touching the fixture. This one cannot: it fails whenever the shipped
/// and fixture copies disagree on the frontmatter that decides how many phases
/// run and how the plan/spec parameters resolve.
#[test]
fn fixture_preserves_the_shipped_schema_and_loop_semantics() {
    let shipped: Markdown = read_doc(&repo_root().join(SHIPPED_PLAN)).into();
    let fixture: Markdown = read_doc(&fixture_dir().join("_implement/implement-plan.md")).into();

    let shipped_fm = shipped.frontmatter();
    let shipped_fm = shipped_fm.as_map();
    let fixture_fm = fixture.frontmatter();
    let fixture_fm = fixture_fm.as_map();

    for key in LOAD_BEARING_PLAN_KEYS {
        assert_eq!(
            fixture_fm.get(*key),
            shipped_fm.get(*key),
            "the Level 2 fixture must reproduce the shipped `{key}` exactly; the \
             fixture's only sanctioned delta is removing the `say:`, `effect:`, and \
             `shell:` side effects. Copy the shipped `{key}` into \
             claudine/cli/tests/fixtures/shipped_implement_route/_implement/implement-plan.md"
        );
    }
}

/// The fixture's delta is frontmatter-only, so its body must be the shipped
/// body. `shipped_prompt_contract`'s logging-instruction test composes the
/// fixture as a stand-in for the shipped prompt and relies on this.
#[test]
fn fixture_body_matches_the_shipped_body() {
    let shipped: Markdown = read_doc(&repo_root().join(SHIPPED_PLAN)).into();
    let fixture: Markdown = read_doc(&fixture_dir().join("_implement/implement-plan.md")).into();

    assert_eq!(
        fixture.content(),
        shipped.content(),
        "the Level 2 fixture must carry the shipped `{SHIPPED_PLAN}` body unchanged; copy \
         it into claudine/cli/tests/fixtures/shipped_implement_route/_implement/implement-plan.md"
    );
}

#[test]
fn plan_fixture_carries_no_side_effect_actions() {
    let source = read_doc(&fixture_dir().join("_implement/implement-plan.md"));
    let markdown: Markdown = source.into();
    let frontmatter = serde_json::to_string(markdown.frontmatter().as_map())
        .expect("frontmatter serializes to JSON");

    for property in ["\"say\"", "\"speak\"", "\"effect\"", "\"shell\""] {
        assert!(!frontmatter.contains(property), "remove {property} from the plan fixture");
    }
}

//! Every shipped document Claudine runs, judged by both of its gates: the
//! schema verdict (trigger discovery, effective schema, and validation over
//! the shipped `claudine/registration/` bundle, the path DMLS and
//! `md schema validate` take) and Claudine's lifecycle parser
//! (`2026-10-30-claudine-recursive-schemas`, Phase 5).
//!
//! L1 checks shipped examples and frozen fixtures. Each document has its
//! own test with an `include_str!` read so CI can select that test alone.
//! The opt-in `prompt-tests` suite also checks live research coordinators
//! and row prompts. Both suites check that their document lists are complete.
//!
//! Whole YAML sequences select the registered sequence kind. The Markdown
//! schema verdict is the passive one: frontmatter is judged as written,
//! before interpolation. So a whole-value `{{ … }}` template under an
//! authored `$schema` parameter, and a caller-supplied required parameter
//! that is absent, are problems here even though a launch supplies or renders
//! them. Every table row that expects problems lists them exactly, and
//! `assert_shipped` also requires each problem to belong to a parameter the
//! document's own `$schema` declares. A problem on a Claudine control would
//! mean the shipped schemas reject a shipped document.
//!
//! The parser verdict parses only: the root lifecycle stacks, the document
//! `loop:` controls, and an inline `sequence:` list. A referenced sequence
//! (the fleets' roster) is not loaded here; the CLI suite's
//! `shipped_fleet_graphs_resolve_per_row_prompt_lifecycles` resolves it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use claudine::composition::{
    CompositionError, CompositionMode, PrepareOptions, ResolvedCompositionSource, parse_lifecycle_config,
    resolve_composition_source_in_context, resolve_loop_config, resolve_sequence_plan,
};
use darkmatter::markdown::Markdown;
use serde_json::Value;

use crate::claudine_schemas::{SchemaRepo, frontmatter_json, problems, shipped_bundle};
use crate::sequence_schema::{yaml_contract, yaml_sequence};

/// Which shipped triggers select a document.
struct Selects {
    claudine: bool,
    inline: bool,
    sequence: bool,
}

const NONE: Selects = Selects { claudine: false, inline: false, sequence: false };
const CLAUDINE: Selects = Selects { claudine: true, inline: false, sequence: false };
const CLAUDINE_AND_SEQUENCE: Selects = Selects { claudine: true, inline: false, sequence: true };

/// The schema verdict a document must get.
enum Schema {
    Valid,
    /// Exactly these `(instance path, text in the message)` problems.
    Invalid(&'static [(&'static str, &'static str)]),
}

use Schema::{Invalid, Valid};

/// Whether Claudine's lifecycle parser accepts the document.
const ACCEPTS: bool = true;

/// One shipped document and its declared verdicts.
struct Shipped<'a> {
    /// The document's path below `claudine/`, for messages.
    label: &'static str,
    text: &'a str,
    selects: Selects,
    schema: Schema,
    parser: bool,
}

/// The parameter names a document's own `$schema` declares: the keys of its
/// mapping, or of every arm of its list.
fn authored_parameters(frontmatter: &Value) -> BTreeSet<String> {
    let arms: Vec<&Value> = match frontmatter.get("$schema") {
        None => Vec::new(),
        Some(Value::Array(arms)) => arms.iter().collect(),
        Some(single) => vec![single],
    };
    arms.into_iter()
        .map(|arm| arm.as_object().expect("every `$schema` arm in the corpus is a mapping"))
        .flat_map(|arm| arm.keys().cloned())
        .collect()
}

/// The top-level property a problem belongs to: the first pointer segment,
/// or for a root problem the property its message quotes first
/// (`"spec" is a required property`).
fn owning_property(pointer: &str, message: &str) -> String {
    match pointer.split('/').nth(1) {
        Some(segment) => segment.to_string(),
        None => message
            .split('"')
            .nth(1)
            .unwrap_or_else(|| panic!("a root problem quotes its property: {message}"))
            .to_string(),
    }
}

/// Claudine's lifecycle parser over the document, parse only: the first
/// error it raises, or `None` when it accepts the document.
fn parser_rejection(repo: &SchemaRepo, path: &Path) -> Option<CompositionError> {
    let context = repo.context();
    let source = resolve_composition_source_in_context(path.to_str().expect("UTF-8 path"), &context)
        .expect("the document resolves");
    parse_document(&source, &context)
}

fn parse_document(
    source: &ResolvedCompositionSource,
    context: &biscuit_file::FileResolutionContext,
) -> Option<CompositionError> {
    let frontmatter = frontmatter_json(&source.markdown);
    let inline_sequence = frontmatter.get("sequence").is_some_and(Value::is_array);
    parse_lifecycle_config(&frontmatter, &source.resolved_path)
        .err()
        .or_else(|| resolve_loop_config(source).err())
        .or_else(|| inline_sequence.then(|| resolve_sequence_plan(source, context).err()).flatten())
}

fn assert_shipped_sequence(label: &str, text: &str, missing: &[&str]) {
    use claudine::composition::sequence::document::prepare_sequence_document_values;
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    use darkmatter::markdown::compose::{RequestSnapshot, capture_resolution_context};

    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let path = repo.write_document(&label.replace('/', "--"), text);
    let verdict = yaml_contract(&discovered, &path, text);
    assert!(verdict.report.valid, "{label}: {:?}", problems(&verdict.report));
    assert!(verdict.list_findings.is_empty(), "{label}: {:?}", verdict.list_findings);

    let context = repo.context();
    let source = yaml_sequence(&path);
    let rejection = parse_document(&source, &context);
    assert!(rejection.is_none(), "{label}: lifecycle and task parser verdict: {rejection:?}");
    let request = RequestSnapshot::new(context.cwd()).with_home(context.home_dir().map(Path::to_path_buf));
    let (_, tree) = capture_resolution_context(&request).expect("capture fixture repository");
    let config = ConfigSnapshot::load_captured(&context, tree.as_ref(), ConfigLoadMode::Passive)
        .expect("fixture configuration");
    let options = PrepareOptions {
        config_snapshot: Some(std::sync::Arc::new(config)),
        ..PrepareOptions::new(context)
    };
    let prepared = prepare_sequence_document_values(&source, options, CompositionMode::ChainedDocument);
    if missing.is_empty() {
        assert!(prepared.is_ok(), "{label}: {:?}", prepared.err());
    } else {
        let Err(CompositionError::MissingProperties { missing: found, .. }) = prepared else {
            panic!("{label}: expected missing inputs {missing:?}, got {:?}", prepared.err());
        };
        assert_eq!(found.iter().map(|property| property.name.as_str()).collect::<Vec<_>>(), missing, "{label}");
    }
}

fn assert_shipped(shipped: &Shipped<'_>) {
    let Shipped { label, text, selects, schema, parser } = shipped;
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let path = repo.write_document(&label.replace('/', "--"), text);
    let judged = discovered
        .judge(
            &path,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
        .expect("judged");
    let sequence = discovered.selects(&path, include_str!("../../../registration/sequence-document.yaml"));

    assert_eq!(
        (judged.claudine, judged.inline, sequence),
        (selects.claudine, selects.inline, selects.sequence),
        "{label}: (composition.yaml, inline-composition.yaml, sequence-document.yaml) selection"
    );
    // The selected payloads are what judged the document, so a valid verdict
    // is not vacuous. A list `$schema` lowers to an `anyOf` root whose
    // properties live in its arms, so only a mapping root is read here.
    let authored = Markdown::try_from(path.as_path()).expect("document loads");
    let authored = frontmatter_json(&authored);
    if !authored.get("$schema").is_some_and(Value::is_array) {
        assert_eq!(judged.properties.contains("initialize"), selects.claudine, "{label}: Claudine's payload applies");
        assert_eq!(judged.properties.contains("sequence"), selects.sequence, "{label}: the sequence payload applies");
    }

    let found = problems(&judged.report);
    match schema {
        Valid => assert!(judged.report.valid, "{label}: {found:?}"),
        Invalid(expected) => {
            assert!(!judged.report.valid, "{label} is invalid");
            for (pointer, needle) in *expected {
                assert!(
                    found.iter().any(|(path, message)| path == pointer && message.contains(needle)),
                    "{label}: expected a problem at `{pointer}` naming `{needle}`, got {found:?}"
                );
            }
            assert_eq!(found.len(), expected.len(), "{label}: no other problem: {found:?}");
        }
    }
    let authored = authored_parameters(&authored);
    for (pointer, message) in &found {
        let property = owning_property(pointer, message);
        assert!(
            authored.contains(&property),
            "{label}: `{pointer}` ({message}) is not an authored `$schema` parameter, so a shipped schema rejects it"
        );
    }

    let rejection = parser_rejection(&repo, &path);
    assert_eq!(rejection.is_none(), *parser, "{label}: lifecycle parser verdict: {rejection:?}");
}

/// Every `.md` file below `directory`.
fn markdown_below(directory: PathBuf) -> Vec<PathBuf> {
    let mut pending = vec![directory];
    let mut found = Vec::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())) {
                pending.push(entry.expect("directory entry").path());
            }
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
    found
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The corpus folders hold exactly the documents this file's tests read,
/// each read by one test. The tests' reads are taken from this file's own
/// `include_str!` literals, so the list cannot drift from the tests.
#[test]
fn every_shipped_document_has_one_test() {
    let manifest = biscuit_test_harness::manifest_dir!();
    let mut listed = markdown_below(manifest.join("../docs/examples"));
    listed.extend(markdown_below(manifest.join("tests/fixtures/frozen_prompts")));
    listed.extend(markdown_below(manifest.join("../cli/tests/fixtures/frozen_prompts")));
    listed.extend([
        manifest.join("../docs/examples/sequence-containers.yaml"),
        manifest.join("../cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml"),
    ]);
    let mut listed: Vec<PathBuf> = listed.iter().map(|path| canonical(path)).collect();
    listed.sort();

    let tests = manifest.join("tests/l1");
    let mut declared: Vec<PathBuf> = include_str!("claudine_schema_shipped_corpus.rs")
        .split("include_str!(")
        .skip(1)
        .filter_map(|rest| rest.trim_start().strip_prefix('"'))
        .map(|rest| rest.split_once('"').expect("a closed literal").0)
        .filter(|literal| literal.ends_with(".md")
            || literal.ends_with("/sequence-containers.yaml")
            || literal.ends_with("/review-loop.yaml"))
        .map(|literal| canonical(&tests.join(literal)))
        .collect();
    declared.sort();

    assert!(listed.len() >= 29, "listed only {} documents", listed.len());
    assert_eq!(declared, listed, "each shipped document is read by exactly one test");
}

// ── Shipped examples ───────────────────────────────────────────────────────

#[test]
fn example_sequence_containers() {
    assert_shipped_sequence(
        "docs/examples/sequence-containers.yaml",
        include_str!("../../../docs/examples/sequence-containers.yaml"),
        &[],
    );
}

// ── Frozen prompt copies (claudine) ────────────────────────────────────────

#[test]
fn frozen_lib_clarify() {
    assert_shipped(&Shipped {
        label: "lib/tests/fixtures/frozen_prompts/prompts/clarify.md",
        text: include_str!("../fixtures/frozen_prompts/prompts/clarify.md"),
        selects: CLAUDINE,
        schema: Invalid(&[("", "\"spec\" is a required property"), ("/doc", "is not a valid file reference")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_lib_review() {
    assert_shipped(&Shipped {
        label: "lib/tests/fixtures/frozen_prompts/prompts/review.md",
        text: include_str!("../fixtures/frozen_prompts/prompts/review.md"),
        selects: NONE,
        schema: Invalid(&[("", "\"spec\" is a required property")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_lib_reviews_cross_platform() {
    assert_shipped(&Shipped {
        label: "lib/tests/fixtures/frozen_prompts/prompts/_reviews/cross-platform.md",
        text: include_str!("../fixtures/frozen_prompts/prompts/_reviews/cross-platform.md"),
        selects: CLAUDINE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_lib_set_spec_schema() {
    assert_shipped(&Shipped {
        label: "lib/tests/fixtures/frozen_prompts/prompts/_set_spec_schema.md",
        text: include_str!("../fixtures/frozen_prompts/prompts/_set_spec_schema.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

// ── Frozen prompt copies (claudine-cli) ────────────────────────────────────

/// The problems of both frozen `implement-plan.md` copies: whole-value
/// templates under authored `file` and `number` parameters, judged as written.
const IMPLEMENT_PLAN_PROBLEMS: &[(&str, &str)] = &[
    ("/plan", "is not a valid file reference"),
    ("/phase", "is not of type \"number\""),
    ("/total_phases", "is not of type \"number\""),
    ("/spec", "is not a valid file reference"),
    ("/log", "is not a valid file reference"),
];

#[test]
fn frozen_cli_implement_plan() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_implement/implement-plan.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_implement/implement-plan.md"),
        selects: CLAUDINE,
        schema: Invalid(IMPLEMENT_PLAN_PROBLEMS),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_shipped_implement_route_implement_plan() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md",
        text: include_str!(
            "../../../cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md"
        ),
        selects: CLAUDINE,
        schema: Invalid(IMPLEMENT_PLAN_PROBLEMS),
        parser: ACCEPTS,
    });
}

/// The three eager inputs the caller supplies at launch; the stored
/// document leaves all three unset.
const PR_DIRTY_PROBLEMS: &[(&str, &str)] = &[
    ("", "\"uncommitted\" is a required property"),
    ("", "\"base\" is a required property"),
    ("", "\"report\" is a required property"),
];

#[test]
fn frozen_cli_pr_dirty_dirty() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/dirty.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/dirty.md"),
        selects: CLAUDINE,
        schema: Invalid(PR_DIRTY_PROBLEMS),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_pr_dirty_push() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/push.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/push.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_pr_dirty_commit() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/pr_dirty/commit.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/pr_dirty/commit.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_clarify() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/clarify.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/clarify.md"),
        selects: CLAUDINE,
        schema: Invalid(&[("", "\"spec\" is a required property"), ("/doc", "is not a valid file reference")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_format() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/format.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/format.md"),
        selects: CLAUDINE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_implement() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/implement.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/implement.md"),
        selects: NONE,
        schema: Invalid(&[("", "\"spec\" is a required property")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_plan() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/plan.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/plan.md"),
        selects: CLAUDINE,
        schema: Invalid(&[("", "\"spec\" is a required property"), ("/plan", "is not a valid file reference")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_review_loop() {
    assert_shipped_sequence(
        "cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml",
        include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/review-loop.yaml"),
        &["spec"],
    );
}

#[test]
fn frozen_cli_review() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/review.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/review.md"),
        selects: NONE,
        schema: Invalid(&[("", "\"spec\" is a required property")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_headless_orchestration() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_headless-orchestration.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_headless-orchestration.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_input_robustness() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_input-robustness.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_input-robustness.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_no_formatting() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_no_formatting.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_no_formatting.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_os() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_os.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_os.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_set_spec_schema() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_set_spec_schema.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_set_spec_schema.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_test_tiers() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_test-tiers.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_test-tiers.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_testing_anti_patterns() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/_testing-anti-patterns.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/_testing-anti-patterns.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_make_it_markdown() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/prompts/make-it-markdown.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

// The nested step of the frozen `complete.yaml` reproduction: both inputs
// arrive from the sequence at launch, so passively they are absent.
#[test]
fn frozen_cli_sequence_state_schema_plan() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/sequence-state-schema/plan.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/sequence-state-schema/plan.md"),
        selects: NONE,
        schema: Invalid(&[("", "\"spec\" is a required property"), ("", "\"plan\" is a required property")]),
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_cli_sequence_state_schema_spec() {
    assert_shipped(&Shipped {
        label: "cli/tests/fixtures/frozen_prompts/sequence-state-schema/spec.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/sequence-state-schema/spec.md"),
        selects: NONE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_agent_errors_research() {
    assert_shipped(&Shipped {
        label: "tests/fixtures/frozen_prompts/claudine/docs/research/providers/agent-errors/_research.md",
        text: include_str!("../../tests/fixtures/frozen_prompts/claudine/docs/research/providers/agent-errors/_research.md"),
        selects: CLAUDINE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_hooks_fleet() {
    assert_shipped(&Shipped {
        label: "../cli/tests/fixtures/frozen_prompts/claudine/docs/research/hooks/_fleet.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/claudine/docs/research/hooks/_fleet.md"),
        selects: CLAUDINE_AND_SEQUENCE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[test]
fn frozen_hooks_research() {
    assert_shipped(&Shipped {
        label: "../cli/tests/fixtures/frozen_prompts/claudine/docs/research/hooks/_research.md",
        text: include_str!("../../../cli/tests/fixtures/frozen_prompts/claudine/docs/research/hooks/_research.md"),
        selects: CLAUDINE,
        schema: Valid,
        parser: ACCEPTS,
    });
}

#[cfg(feature = "prompt-tests")]
mod research {
    use super::*;

    fn research_root() -> PathBuf {
        // The L1 input index treats a literal directory read as a dependency
        // on every provider report, even inside an opt-in module.
        const WORKFLOWS: &str = "../docs/research";
        biscuit_test_harness::manifest_dir!().join(WORKFLOWS)
    }

    macro_rules! documents {
        ($($case:ident, $path:literal, $selects:ident;)*) => {
            const DOCUMENTS: &[&str] = &[$($path,)*];

            $(#[test]
            fn $case() {
                let label = concat!("docs/research/", $path);
                let path = research_root().join($path);
                let text = std::fs::read_to_string(path).expect(label);
                assert_shipped(&Shipped {
                    label,
                    text: &text,
                    selects: $selects,
                    schema: Valid,
                    parser: ACCEPTS,
                });
            })*
        };
    }

    #[test]
    fn every_research_document_has_one_test() {
        let mut listed = Vec::new();
        // A research topic is a folder of `docs/research/` or of one of its
        // subject areas (`providers/`, `local-ai/`, …).
        let research = research_root();
        let children = |dir: &Path| -> Vec<PathBuf> {
            let entries = std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
            entries.map(|entry| entry.expect("directory entry").path()).filter(|path| path.is_dir()).collect()
        };
        for area in children(&research) {
            for topic in std::iter::once(area.clone()).chain(children(&area)) {
                for name in ["_fleet.md", "_research.md"] {
                    if topic.join(name).is_file() {
                        listed.push(topic.join(name));
                    }
                }
            }
        }
        let mut declared: Vec<_> = DOCUMENTS.iter().map(|path| research.join(path)).collect();
        declared.sort();
        listed.sort();
        assert!(listed.len() > 40, "listed only {} documents", listed.len());
        assert_eq!(declared, listed);
    }

    documents! {
        acp_fleet, "providers/acp/_fleet.md", CLAUDINE_AND_SEQUENCE;
        acp_research, "providers/acp/_research.md", CLAUDINE;
        agent_cli_fleet, "providers/agent-cli/_fleet.md", CLAUDINE_AND_SEQUENCE;
        agent_cli_research, "providers/agent-cli/_research.md", CLAUDINE;
        agent_errors_fleet, "providers/agent-errors/_fleet.md", CLAUDINE_AND_SEQUENCE;
        agent_errors_research, "providers/agent-errors/_research.md", CLAUDINE;
        agent_logging_fleet, "providers/agent-logging/_fleet.md", CLAUDINE_AND_SEQUENCE;
        agent_logging_research, "providers/agent-logging/_research.md", CLAUDINE;
        agent_models_fleet, "providers/agent-models/_fleet.md", CLAUDINE_AND_SEQUENCE;
        agent_models_research, "providers/agent-models/_research.md", CLAUDINE;
        agent_permissions_fleet, "providers/agent-permissions/_fleet.md", CLAUDINE_AND_SEQUENCE;
        agent_permissions_research, "providers/agent-permissions/_research.md", CLAUDINE;
        hooks_fleet, "hooks/_fleet.md", CLAUDINE_AND_SEQUENCE;
        hooks_research, "hooks/_research.md", CLAUDINE;
        local_runners_fleet, "local-ai/local_runners/_fleet.md", CLAUDINE_AND_SEQUENCE;
        local_runners_research, "local-ai/local_runners/_research.md", CLAUDINE;
        mcp_fleet, "providers/mcp/_fleet.md", CLAUDINE_AND_SEQUENCE;
        mcp_research, "providers/mcp/_research.md", CLAUDINE;
        memory_fleet, "providers/memory/_fleet.md", CLAUDINE_AND_SEQUENCE;
        memory_research, "providers/memory/_research.md", CLAUDINE;
        model_config_fleet, "providers/model-config/_fleet.md", CLAUDINE_AND_SEQUENCE;
        model_config_research, "providers/model-config/_research.md", CLAUDINE;
        model_serving_api_standards_research, "model-serving-api-standards/_research.md", CLAUDINE_AND_SEQUENCE;
        non_interactive_sessions_fleet, "providers/non-interactive-sessions/_fleet.md", CLAUDINE_AND_SEQUENCE;
        non_interactive_sessions_research, "providers/non-interactive-sessions/_research.md", CLAUDINE;
        plugins_fleet, "providers/plugins/_fleet.md", CLAUDINE_AND_SEQUENCE;
        plugins_research, "providers/plugins/_research.md", CLAUDINE;
        reasoning_level_fleet, "providers/reasoning-level/_fleet.md", CLAUDINE_AND_SEQUENCE;
        reasoning_level_research, "providers/reasoning-level/_research.md", CLAUDINE;
        resume_fleet, "providers/resume/_fleet.md", CLAUDINE_AND_SEQUENCE;
        resume_research, "providers/resume/_research.md", CLAUDINE;
        signals_fleet, "providers/signals/_fleet.md", CLAUDINE_AND_SEQUENCE;
        signals_research, "providers/signals/_research.md", CLAUDINE;
        skills_fleet, "providers/skills/_fleet.md", CLAUDINE_AND_SEQUENCE;
        skills_research, "providers/skills/_research.md", CLAUDINE;
        slash_commands_fleet, "providers/slash-commands/_fleet.md", CLAUDINE_AND_SEQUENCE;
        slash_commands_research, "providers/slash-commands/_research.md", CLAUDINE;
        steering_fleet, "providers/steering/_fleet.md", CLAUDINE_AND_SEQUENCE;
        steering_research, "providers/steering/_research.md", CLAUDINE;
        subagents_fleet, "providers/subagents/_fleet.md", CLAUDINE_AND_SEQUENCE;
        subagents_research, "providers/subagents/_research.md", CLAUDINE;
        system_prompt_fleet, "providers/system-prompt/_fleet.md", CLAUDINE_AND_SEQUENCE;
        system_prompt_research, "providers/system-prompt/_research.md", CLAUDINE;
        usage_fleet, "providers/usage/_fleet.md", CLAUDINE_AND_SEQUENCE;
        usage_research, "providers/usage/_research.md", CLAUDINE;
    }
}

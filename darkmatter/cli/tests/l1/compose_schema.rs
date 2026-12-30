//! Integration tests for schema validation in the `md compose` pipeline.
//!
//! Exercises the binary (not the in-process library) so that exit status,
//! styled `BlockError` rendering, stderr routing, and the top-level error
//! handler are all covered end-to-end.

use crate::common;

use common::CliProcessFixture;
use darkmatter::markdown::Markdown;
use predicates::prelude::*;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn write_file(dir: &Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    let mut f = fs::File::create(&path).unwrap();
    f.write_all(content.as_bytes()).unwrap();
    path
}

fn read_to_string(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn repository_root(process: &CliProcessFixture) -> PathBuf {
    let checkout = biscuit_test_harness::manifest_dir!()
        .parent()
        .and_then(Path::parent)
        .expect("darkmatter CLI crate should live two levels below the repository root")
        .to_path_buf();
    let root = process.cwd().to_path_buf();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("prompts")).unwrap();
    // Frozen copies, intentionally not kept in step with `prompts/`.
    let frozen = checkout.join("darkmatter/cli/tests/fixtures/frozen_prompts/prompts");
    for prompt in ["plan.md", "_input-robustness.md"] {
        fs::copy(frozen.join(prompt), root.join("prompts").join(prompt)).unwrap();
    }
    let route = "darkmatter/cli/tests/fixtures/shipped_plan_route";
    fs::create_dir_all(root.join(route)).unwrap();
    fs::copy(
        checkout.join(route).join("spec.md"),
        root.join(route).join("spec.md"),
    )
    .unwrap();
    root
}

#[test]
fn shipped_plan_prompt_anchors_caller_file_from_repository_root() {
    let process = CliProcessFixture::new();
    let root = repository_root(&process);

    process
        .command_builder()
        .ambient_context(&root)
        .build()
        .args([
            "compose",
            "prompts/plan.md",
            "spec=darkmatter/cli/tests/fixtures/shipped_plan_route/spec.md",
            "--disable", "baseline-schema",
            "--disable", "schema-triggers",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "darkmatter/cli/tests/fixtures/shipped_plan_route/plan.md",
        ));
}

#[test]
fn shipped_plan_prompt_anchors_caller_file_from_package_area() {
    let process = CliProcessFixture::new();
    let root = repository_root(&process);
    let package = root.join("darkmatter");
    fs::create_dir_all(&package).unwrap();

    process
        .command_builder()
        .ambient_context(&package)
        .build()
        .args([
            "compose",
            "../prompts/plan.md",
            "spec=cli/tests/fixtures/shipped_plan_route/spec.md",
            "--disable", "baseline-schema",
            "--disable", "schema-triggers",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "darkmatter/cli/tests/fixtures/shipped_plan_route/plan.md",
        ));
}

// ── High #2: planner-prompt CLI regression ──────────────────────────────────

/// The originating bug: a document with `$schema` requiring `spec`, an empty
/// `spec: ""`, and `dir: "$(dirname '{{ spec }}')"` used to surface as a
/// cryptic `dirname` shell error. With the always-on schema-validation stage,
/// `md compose` must exit non-zero with the styled `BlockError`, mention the
/// failing property (`spec`), and never reach shell expansion (so a sentinel
/// command in `$(...)` must NOT leave any side effect, and `dirname` must NOT
/// appear in the rendered output).
#[test]
fn compose_fails_fast_with_schema_block_before_shell_expansion() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let sentinel = tmp.join("SENTINEL");
    let sentinel_arg = sentinel.to_string_lossy().to_string();

    // Use a sentinel command that would create a file if shell expansion ran.
    let content = format!(
        "---\n\
        $schema:\n  spec: 'string(min(1); required)'\n\
        spec: \"\"\n\
        dir: \"$(touch {} && dirname '{{{{ spec }}}}')\"\n\
        ---\nBody\n",
        sentinel_arg,
    );
    let doc = write_file(tmp, "planner.md", &content);

    let assert = process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .failure();
    let output = assert.get_output();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        stderr.lines().any(|line| line.trim_start().starts_with("■ Error: ") && line.ends_with("(parameters/invalid-value)")),
        "expected the schema violation's entry on stderr, got stderr:\n{stderr}\nstdout:\n{stdout}",
    );
    assert!(
        stderr.contains("spec"),
        "expected failing property `spec` to appear on stderr, got:\n{stderr}",
    );
    // Shell expansion must not have run — the rendered block must not contain
    // any `dirname` message and the sentinel file must not exist. The
    // entry's source excerpt quotes the authored command itself.
    // Whitespace is dropped because a long temporary path wraps that line.
    let packed = |text: &str| text.split_whitespace().collect::<String>();
    let quoted = packed(&format!("$(touch {sentinel_arg} && dirname"));
    assert!(
        !packed(&common::unwrapped(&stderr)).replace(&quoted, "").contains("dirname") && !stdout.contains("dirname"),
        "expected shell expansion to never run, but `dirname` leaked into output:\nstderr:\n{stderr}\nstdout:\n{stdout}",
    );
    assert!(
        !sentinel.exists(),
        "shell sentinel `{}` was created — schema validation did not fail fast before shell expansion",
        sentinel.display(),
    );

    // The entry's location names the source path so authors can jump to it.
    assert!(
        stderr.contains("planner.md"),
        "expected source path on stderr, got:\n{stderr}",
    );
}

#[test]
fn compose_with_required_property_supplied_succeeds() {
    let process = CliProcessFixture::new();
    process.write_file("design.md", "# Design\n");
    let content = "---\n\
        $schema:\n  spec: 'string(min(1); required)'\n\
        spec: design.md\n\
        ---\nBody\n";
    let doc = process.write_file("planner-ok.md", content);

    process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("Body"));
}

/// A required property the document leaves out composes with its schema
/// default, in the frontmatter and the body, and the source file keeps its
/// bytes.
#[test]
fn compose_fills_a_required_default_without_editing_the_source() {
    let process = CliProcessFixture::new();
    let content = "---\n$schema:\n  greeting: 'string(required; default(hello))'\n---\nSay {{ greeting }}\n";
    let doc = process.write_file("defaulted.md", content);

    let (stdout, frontmatter) = composed_document(&process, &doc, &[]);

    assert_eq!(frontmatter.get("greeting"), Some(&serde_json::json!("hello")), "{stdout}");
    assert!(stdout.contains("Say hello"), "{stdout}");
    assert_eq!(read_to_string(&doc), content);
}

// ── Medium #4: md compose ↔ md schema validate parity ───────────────────────

/// Both `md compose` and `md schema validate` consume the same input file and
/// the same underlying `DarkmatterSchemas::validate`. They must agree:
/// - both fail (non-zero exit) for the same failing property when it is
///   missing/blank;
/// - both succeed when the failing property is supplied via positional
///   `key=value` setter.
#[test]
fn compose_and_schema_validate_agree_on_same_document() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let content = "---\n\
        $schema:\n  title: 'string(min(1); required)'\n\
        ---\nBody\n";
    let doc = write_file(tmp, "post.md", content);

    // Both fail without the required property.
    let validate_failure = process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .assert()
        .failure();
    let validate_stdout =
        String::from_utf8_lossy(&validate_failure.get_output().stdout).to_string();
    assert!(
        validate_stdout.contains("title"),
        "schema validate should mention failing property `title`, got:\n{validate_stdout}",
    );

    let compose_failure = process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .failure();
    let compose_stderr = String::from_utf8_lossy(&compose_failure.get_output().stderr).to_string();
    assert!(
        compose_stderr.contains("title"),
        "compose should mention failing property `title`, got:\n{compose_stderr}",
    );

    // Both succeed when the required property is supplied via positional
    // `title=...` setter (compose uses the same shorthand-set machinery via
    // its positional ARGS; schema validate has parity via its assignment
    // positional support).
    process
        .command()
        .args(["schema", "validate"])
        .arg(&doc)
        .arg("title=Hello")
        .assert()
        .success();

    process
        .command()
        .args(["compose"])
        .arg(&doc)
        .arg("title=Hello")
        .assert()
        .success();
}

// ── Schema-preparation failure surfaces the diagnostic ──────────────────────

/// Schema preparation errors (malformed `$schema`, unresolved reference)
/// arrive at the renderer with an empty problem list and the diagnostic in
/// `summary`. The styled block must surface that diagnostic so users see
/// the root cause instead of just the path.
#[test]
fn compose_renders_summary_for_schema_preparation_failure() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "bad-schema.md",
        "---\n$schema: ./does-not-exist.yaml\ntitle: hi\n---\nBody\n",
    );

    let assert = process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);

    assert!(
        stderr.lines().any(|line| line.trim_start().starts_with("■ Error: ") && line.ends_with("(schema/missing-file)")),
        "expected the schema preparation entry on stderr, got:\n{stderr}",
    );
    // The typed failure must be visible — not just the path.
    assert!(
        stderr.contains("No file matches the schema reference `./does-not-exist.yaml`"),
        "expected the template's resolution failure on stderr, got:\n{stderr}",
    );
}

// ── Source-path link on styled error ────────────────────────────────────────

/// Ensure the source file path appears in the rendered block (the styled
/// renderer wraps it in OSC8, but the literal path text is still emitted).
#[test]
fn compose_block_includes_source_path() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "needs-title.md",
        "---\n$schema:\n  title: 'string(required)'\n---\nBody\n",
    );

    let assert = process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let _ = read_to_string(&doc);

    assert!(
        stderr.contains("needs-title.md"),
        "expected file name in styled block stderr, got:\n{stderr}",
    );
}

// ── review-1 Medium #3: `md compose --frontmatter` write-back serialization ──
//
// The library unit tests in `compose::schema_validation` prove that
// `schema_validation::run` mutates the in-memory frontmatter. These CLI tests
// close the gap the review flagged: that the coerced values actually serialize
// into the composed document after the *full* pipeline — the user-visible
// output. Each composes with `--frontmatter`, re-parses the emitted document,
// and asserts the serialized frontmatter holds real JSON types. Re-parsing (vs
// matching raw YAML text) is robust against the serializer's quote-style
// choices while still proving the on-disk bytes round-trip to the right type.

/// Composes `doc` with `--frontmatter` and re-parses the emitted document so
/// callers can inspect the *serialized* frontmatter's real JSON types.
fn composed_frontmatter(
    process: &CliProcessFixture,
    doc: &Path,
) -> serde_json::Map<String, serde_json::Value> {
    composed_document(process, doc, &[]).1
}

fn composed_document(
    process: &CliProcessFixture,
    doc: &Path,
    extra_args: &[&str],
) -> (String, serde_json::Map<String, serde_json::Value>) {
    let assert = process
        .command()
        .args(["compose", "--frontmatter"])
        .arg(doc)
        .args(extra_args)
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).to_string();
    let reparsed: Markdown = stdout.as_str().into();
    let frontmatter = reparsed
        .frontmatter()
        .as_map()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    (stdout, frontmatter)
}

#[test]
fn compose_frontmatter_serializes_real_boolean() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "boolean.md",
        "---\n$schema:\n  has_spec: boolean\nhas_spec: \"true\"\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("has_spec"), Some(&serde_json::json!(true)));
}

#[test]
fn compose_frontmatter_serializes_real_number() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "number.md",
        "---\n$schema:\n  n: number\nn: \"42\"\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("n"), Some(&serde_json::json!(42)));
}

#[test]
fn compose_frontmatter_serializes_string_reverse_coercion() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    // A real number `42` against a `string` field is reverse-coerced to "42";
    // the composed output must store (and serialize) it as a real string.
    let doc = write_file(
        tmp,
        "string.md",
        "---\n$schema:\n  spec: 'string(required)'\nspec: 42\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("spec"), Some(&serde_json::json!("42")));
}

#[test]
fn compose_frontmatter_keeps_boolish_as_written() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    // `boolish` validates the `True` spelling and keeps it exactly as written.
    let doc = write_file(
        tmp,
        "boolish.md",
        "---\n$schema:\n  flag: boolish\nflag: \"True\"\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("flag"), Some(&serde_json::json!("True")));
}

#[test]
fn compose_frontmatter_keeps_numberlike_as_written() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "numberlike.md",
        "---\n$schema:\n  n: numberlike\nn: \"042\"\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("n"), Some(&serde_json::json!("042")));
}

/// The conversion engine through the real binary: lenient number text and a
/// boolean word convert and are written into the composed frontmatter.
#[test]
fn compose_frontmatter_writes_engine_conversions() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "engine.md",
        "---\n$schema:\n  n: number\n  draft: boolean\n  tags: '(boolean | number)[]'\n\
         n: \"1_000\"\ndraft: \"On\"\ntags: [\"2\", \"yes\"]\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("n"), Some(&serde_json::json!(1000)));
    assert_eq!(fm.get("draft"), Some(&serde_json::json!(true)));
    assert_eq!(fm.get("tags"), Some(&serde_json::json!([2, true])));
}

/// A value the engine cannot convert fails composition with the engine's
/// reason, and the source document is left as written.
#[test]
fn compose_reports_the_engine_reason_for_a_failed_conversion() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let source = "---\n$schema:\n  n: number\n  flag: boolean\nn: \"9007199254740993\"\nflag: \"yes\"\n---\nBody\n";
    let doc = write_file(tmp, "inexact.md", source);
    let assert = process.command().args(["compose", "--frontmatter"]).arg(&doc).assert().failure();
    // The rendered block wraps long lines; compare its words.
    let stderr = darkmatter::testing::strip_ansi_codes(&String::from_utf8_lossy(&assert.get_output().stderr))
        .replace('┃', " ");
    let words = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains("the number cannot be represented exactly"), "{stderr}");
    // The source excerpt shows neighboring lines; no entry names `/flag`.
    assert!(!words.contains("/flag"), "only the failing value is reported: {stderr}");
    assert_eq!(read_to_string(&doc), source);
}

#[test]
fn compose_frontmatter_serializes_typed_array() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "array.md",
        "---\n$schema:\n  flags: 'boolean[]'\nflags:\n  - \"true\"\n  - \"false\"\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("flags"), Some(&serde_json::json!([true, false])));
}

#[test]
fn compose_frontmatter_serializes_root_union_write_back() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    // A 3-arm root union (mirrors prompts/implement.md) where every arm types
    // the `has_*` trio as boolean. The frontmatter holds them as strings; the
    // composed output must serialize them as real booleans via the
    // first-validating-arm coercion path.
    let doc = write_file(
        tmp,
        "union.md",
        "---\n\
         $schema:\n\
        \x20 - review: string(required)\n\
        \x20   has_spec: boolean\n\
        \x20   has_plan: boolean\n\
        \x20   has_review: boolean\n\
        \x20 - spec: string(required)\n\
        \x20   has_spec: boolean\n\
        \x20   has_plan: boolean\n\
        \x20   has_review: boolean\n\
        \x20 - plan: string(required)\n\
        \x20   has_spec: boolean\n\
        \x20   has_plan: boolean\n\
        \x20   has_review: boolean\n\
         spec: design.md\n\
         has_spec: \"true\"\n\
         has_plan: \"false\"\n\
         has_review: \"false\"\n\
         ---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    assert_eq!(fm.get("has_spec"), Some(&serde_json::json!(true)));
    assert_eq!(fm.get("has_plan"), Some(&serde_json::json!(false)));
    assert_eq!(fm.get("has_review"), Some(&serde_json::json!(false)));
}

/// Declared optional parameters the document never wrote stay absent from
/// the composed frontmatter, and writing that output and recomposing it is
/// stable.
#[test]
fn compose_frontmatter_never_writes_unset_optional_parameters_and_is_stable_after_recompose() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let source = write_file(
        tmp,
        "source.md",
        "---\n\
         $schema:\n\
        \x20 first_optional: string\n\
        \x20 required_name: 'string(required)'\n\
        \x20 second_optional: boolean\n\
         required_name: ready\n\
         ---\nBody\n",
    );

    let (first_output, first_frontmatter) = composed_document(&process, &source, &[]);
    assert!(!first_frontmatter.contains_key("first_optional"), "{first_output}");
    assert!(!first_frontmatter.contains_key("second_optional"), "{first_output}");
    assert_eq!(first_frontmatter.get("required_name"), Some(&serde_json::json!("ready")));

    let persisted = write_file(tmp, "persisted.md", &first_output);
    let (second_output, second_frontmatter) = composed_document(&process, &persisted, &[]);
    assert_eq!(second_frontmatter, first_frontmatter);
    assert_eq!(second_output, first_output);
}

#[test]
fn compose_frontmatter_keeps_a_caller_supplied_optional_parameter() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "supplied-parameter.md",
        "---\n$schema:\n  commit_message: string\n---\nBody\n",
    );

    let (_, fm) = composed_document(&process, &doc, &["commit_message=chore: x"]);
    assert_eq!(
        fm.get("commit_message"),
        Some(&serde_json::json!("chore: x"))
    );
}

#[test]
fn compose_without_an_effective_schema_does_not_synthesize_frontmatter() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(tmp, "no-schema.md", "---\nexisting: value\n---\nBody\n");

    let (_, fm) = composed_document(
        &process,
        &doc,
        &["--disable", "baseline-schema", "--disable", "schema-triggers"],
    );
    assert_eq!(fm.len(), 1);
    assert_eq!(fm.get("existing"), Some(&serde_json::json!("value")));
}

#[test]
fn declared_unset_and_undeclared_properties_are_both_null_in_subtree_compose() {
    let process = CliProcessFixture::new();
    use darkmatter::markdown::compose::EffectiveStateBuilder;
    use darkmatter::markdown::compose::subtree::SubtreeCompose;

    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "strict-root.md",
        "---\n$schema:\n  commit_message: string\n---\nBody\n",
    );
    let fm = composed_frontmatter(&process, &doc);
    let state = EffectiveStateBuilder::new()
        .with_frontmatter(fm.into_iter().collect())
        .build()
        .unwrap();

    let rendered = SubtreeCompose::new(&serde_json::json!("message={{ commit_message }}"), &state)
        .compose()
        .unwrap();
    assert_eq!(rendered, serde_json::json!("message="));

    // An undeclared name (here a typo) is an absent property: valid, `null`.
    let undeclared = SubtreeCompose::new(&serde_json::json!("{{ commit_mesage }}"), &state)
        .compose()
        .expect("an undeclared property is not an error");
    assert_eq!(undeclared, serde_json::Value::Null);
}

#[test]
fn optional_null_and_supplied_empty_string_remain_distinct_in_body_expressions() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "optional-expressions.md",
        "---\n\
         $schema:\n\
        \x20 optional: string\n\
         ---\n\
         is-null={{ is_null(optional) ? 'yes' : 'no' }}\n\
         truthy={{ optional ? 'yes' : 'no' }}\n\
         is-string={{ is_string(optional) ? 'yes' : 'no' }}\n",
    );

    process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("is-null=yes"))
        .stdout(predicate::str::contains("truthy=no"))
        .stdout(predicate::str::contains("is-string=no"));

    process
        .command()
        .args(["compose"])
        .arg(&doc)
        .arg("optional=")
        .assert()
        .success()
        .stdout(predicate::str::contains("is-null=no"))
        .stdout(predicate::str::contains("truthy=no"))
        .stdout(predicate::str::contains("is-string=yes"));
}

/// The schema stage writes defaults and nothing else: an unwritten optional
/// property has no key before or after it, while a defaulted one gains its
/// key there.
#[test]
fn the_schema_stage_writes_a_default_but_never_an_unset_property() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    let doc = write_file(
        tmp,
        "pre-schema-interpolation.md",
        "---\n\
         $schema:\n\
        \x20 optional: string\n\
        \x20 defaulted: string(default(x))\n\
         optional_was_present: \"{{ has_key(fm, 'optional') }}\"\n\
         ---\n\
         before-schema={{ optional_was_present }}\n\
         after-schema={{ has_key(fm, 'optional') }}\n\
         defaulted={{ has_key(fm, 'defaulted') }}\n",
    );

    process
        .command()
        .args(["compose"])
        .arg(&doc)
        .assert()
        .success()
        .stdout(predicate::str::contains("before-schema=false"))
        .stdout(predicate::str::contains("after-schema=false"))
        .stdout(predicate::str::contains("defaulted=true"));
}

// ── A missing key and `null` take a default; declared is not written ────────

/// `md schema validate` reports every default it relied on (an optional
/// one, and one replacing a written `null`) and leaves the file as written;
/// `md compose --frontmatter` then shows those defaults and no key for the
/// declared but unwritten `note`, and the source is still unchanged.
#[test]
fn defaults_fill_missing_and_null_values_without_editing_the_source() {
    let fixture = CliProcessFixture::named("compose_schema_defaults_fill_missing_and_null");
    let text = "---\n$schema:\n  retries: number(default(3))\n  mode: string(required; default(auto))\n  note: string\nmode: null\n---\n[{{ retries }}][{{ mode }}][{{ note }}]\n";
    let source = fixture.write_file("cwd/doc.md", text);

    let validated = fixture
        .command()
        .args(["schema", "validate"])
        .arg(&source)
        .args(["--output", "json"])
        .assert()
        .success();
    let report: serde_json::Value = serde_json::from_slice(&validated.get_output().stdout).unwrap();
    assert_eq!(
        report["files"][0]["defaults"],
        serde_json::json!([
            { "path": "retries", "value": 3, "schema_location": "/properties/retries/default" },
            { "path": "mode", "value": "auto", "schema_location": "/properties/mode/default" },
        ]),
        "{report:#}"
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), text, "validation never edits the file");

    let composed = fixture.command().arg("compose").arg(&source).arg("--frontmatter").assert().success();
    let output = String::from_utf8_lossy(&composed.get_output().stdout).to_string();
    let frontmatter = output.split("---").nth(1).unwrap_or_default();
    assert!(frontmatter.contains("retries: 3"), "{output}");
    assert!(frontmatter.contains("mode: auto"), "{output}");
    assert!(
        !frontmatter.lines().any(|line| line.starts_with("note:")),
        "a declared but unwritten key is not written: {output}"
    );
    assert!(output.contains("[3][auto][]"), "{output}");
    assert_eq!(fs::read_to_string(&source).unwrap(), text, "composition never edits the file");
}

/// A missing eager-file target a schema default supplied has no frontmatter
/// text to correct: the entry names the default, in the type file a
/// `Name@file` import read it from, instead of the frontmatter.
#[test]
fn compose_hint_directs_a_default_problem_to_the_importing_types_file() {
    let process = CliProcessFixture::new();
    let tmp = process.cwd();
    fs::create_dir_all(tmp.join("types")).unwrap();
    write_file(&tmp.join("types"), "types.yaml", "kind: schema\ntypes:\n  Doc: file(required; eager; default(./note.md))\n");
    let doc = write_file(tmp, "doc.md", "---\n$schema:\n  doc: Doc@./types/types.yaml\n---\nBody\n");

    let assert = process.command().args(["compose"]).arg(&doc).assert().code(1);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    // The block wraps at the terminal width; compare its words.
    let words = stderr.split_whitespace().collect::<Vec<_>>().join(" ");

    // A color terminal styles the backticked spans; plain output keeps them.
    let words = words.replace('`', "");
    assert!(words.contains("The value is the schema default declared at /properties/doc/default in"), "{stderr}");
    assert!(words.contains("types.yaml. Fix the default in the schema, or supply a value that replaces it."), "{stderr}");
    assert!(!words.to_lowercase().contains("correct the frontmatter"), "{stderr}");
}

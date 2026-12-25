use crate::common;
use common::CliProcessFixture;

/// A fixture whose launch directory is a repository this test built.
///
/// Every report below reads the launch context, so the launch directory has to
/// be a repository — but it never has to be *this* repository. Pointing the
/// suite at the rusty-biscuit checkout made each of these ~24 processes walk
/// the monorepo and render its real contents; an empty `git init` proves the
/// same contract (`ctx.repo_root` resolves, rows are non-null) against topology
/// the test wrote.
fn repository_fixture() -> CliProcessFixture {
    let fixture = CliProcessFixture::named("context-command");
    fixture.initialize_repository();
    fixture
}

#[test]
fn context_default_exits_zero_and_produces_stdout() {
    let assert = repository_fixture()
        .command()
        .args(["context"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(!stdout.is_empty(), "default context should produce stdout");
    assert!(
        stdout.contains("ctx.today"),
        "should display ctx.today; got: {stdout}"
    );
    assert!(
        stdout.contains("Property"),
        "should have Property column; got: {stdout}"
    );
    assert!(
        stdout.contains("Description"),
        "should have Description column; got: {stdout}"
    );

    // One heading per `ctx` category, in the namespace's `categories:` order.
    let headings: Vec<String> = strip_ansi(&stdout)
        .lines()
        .filter(|line| {
            !line.trim().is_empty()
                && !line.starts_with(' ')
                && !line.chars().any(|ch| ('\u{2500}'..='\u{257F}').contains(&ch))
        })
        .map(|line| line.trim().to_string())
        .collect();
    assert_eq!(
        headings,
        [
            "Invocation",
            "Document",
            "Date and Time",
            "Repository",
            "File Changes",
            "Languages",
            "Documents",
            "Operating System",
            "Hardware",
            "Network",
            "Agent",
        ],
        "default report headings; got: {stdout}"
    );
}

#[test]
fn context_default_works_outside_repo() {
    // Deliberately *not* `repository_fixture()`: the fixture workspace is built
    // under the system temp directory and is never a repository until a test
    // makes it one, which is exactly this row's precondition.
    let assert = CliProcessFixture::named("context-command-outside-repo")
        .command()
        .args(["context"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("ctx.today"),
        "should show ctx.today outside repo; got: {stdout}"
    );
    assert!(
        stdout.contains("Property"),
        "should have Property column outside repo; got: {stdout}"
    );
}

#[test]
fn context_values_exits_zero_and_produces_stdout() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--values"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(!stdout.is_empty(), "--values should produce stdout");
    assert!(
        stdout.contains("ctx.today"),
        "should display ctx.today; got: {stdout}"
    );
    assert!(
        stdout.contains("Value"),
        "should have Value column; got: {stdout}"
    );
    assert!(
        !stdout.contains("Description"),
        "should NOT have Description column; got: {stdout}"
    );
}

/// Verify that the canonical keys behind the date aliases render with real
/// values. The aliases (`ctx.utc`/`ctx.dow`/`ctx.dow_abbr`) are themselves
/// first-class descriptor rows in the `Date and Time` category, but their
/// canonical counterparts must also resolve to non-null values.
///
/// Absorbs the former `context_values_renders_non_null_for_canonical_keys`,
/// which asked the identical question of `ctx.today` through a second launch of
/// the same command. The two names described one contract, and the pair was
/// easy to read as broader coverage than it was; `ctx.today` is now the fourth
/// key in the list below, so every assertion the pair made still runs.
#[test]
fn context_values_renders_canonical_keys_non_null() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--values"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);

    // Check canonical keys that correspond to the old aliases, plus `ctx.today`,
    // which always resolves and so is the strictest sentinel of the four.
    for key in ["ctx.now_utc", "ctx.day", "ctx.day_abbr", "ctx.today"] {
        let row = stdout
            .lines()
            .find(|line| line.contains(key))
            .unwrap_or_else(|| panic!("expected a row for {key}; got stdout:\n{stdout}"));
        assert!(
            !row.contains("null"),
            "{key} row must contain a real value, not `null`; row: {row}",
        );
    }
}

#[test]
fn context_expressions_exits_zero_and_produces_stdout() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--expressions"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(!stdout.is_empty(), "--expressions should produce stdout");
    assert!(
        stdout.contains("Operator Precedence"),
        "should show precedence; got: {stdout}"
    );
    assert!(
        stdout.contains("Truthiness"),
        "should show truthiness; got: {stdout}"
    );
    assert!(
        stdout.contains("Unary Operators"),
        "should show unary operators; got: {stdout}"
    );
    assert!(
        stdout.contains("Comparison Operators"),
        "should show comparison operators; got: {stdout}"
    );
    assert!(
        stdout.contains("Arithmetic Operators"),
        "should show arithmetic operators; got: {stdout}"
    );
    assert!(
        stdout.contains("Variable Access"),
        "should show variable access; got: {stdout}"
    );
    assert!(
        stdout.contains("Null Propagation"),
        "should show null propagation; got: {stdout}"
    );
    assert!(
        stdout.contains("Functions"),
        "should show functions; got: {stdout}"
    );
}

#[test]
fn context_side_effects_exits_zero_and_produces_stdout() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--side-effects"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stdout.contains("Darkmatter Side-Effect Capabilities"),
        "--side-effects should show capability catalog on stdout; got: {stdout}"
    );
    assert!(
        stdout.contains("FilesystemWrite") || stdout.contains("Network") || stdout.contains("MarkdownMutation"),
        "--side-effects should show safety classifications; got: {stdout}"
    );
    assert!(
        stderr.contains("--expressions"),
        "stderr must carry the --expressions hint; got: {stderr}"
    );
}

/// Regression: review-2 finding "tables are parsed with the first data row
/// as the header" — verify the rendered output now contains the real
/// `Value` / `Falsy` headers from the Truthiness table rather than the
/// first data row's contents being promoted to a header.
#[test]
fn context_expressions_truthiness_table_uses_real_headers() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--expressions"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);

    // Find the Truthiness section, then look for `Value` and `Falsy` in the
    // bytes that follow it. These are the documented column headers; if the
    // parser regressed they would be replaced by the first data row's
    // contents (`null` / `yes`).
    let truthiness_idx = stdout
        .find("Truthiness")
        .unwrap_or_else(|| panic!("expected Truthiness heading; got stdout:\n{stdout}"));
    let after = &stdout[truthiness_idx..];

    assert!(
        after.contains("Value"),
        "Truthiness table must carry the documented `Value` header; \
         output after heading:\n{after}",
    );
    assert!(
        after.contains("Falsy"),
        "Truthiness table must carry the documented `Falsy` header; \
         output after heading:\n{after}",
    );
}

/// F5: inline-code spans must render through one Prose-aware path. In plain
/// (`NO_COLOR`) output that means visible backticks and — crucially — never the
/// raw `<inverse>` Prose markup that leaks when `render_inline_code` output is
/// dropped into a `TableCellContent::Text` without rendering. The `||` mode
/// header and the operator cells both carry inline code.
#[test]
fn context_expressions_inline_code_renders_without_leaking_markup() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--expressions"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);

    // The modes-table header keeps its visible backticks in plain output.
    assert!(
        stdout.contains("`||`"),
        "plain expressions report must keep visible backticks on the `||` header; got:\n{stdout}"
    );
    // No raw Prose markup may leak into any header or cell.
    assert!(
        !stdout.contains("<inverse>") && !stdout.contains("</inverse>"),
        "plain output must not contain raw <inverse> markup; got:\n{stdout}"
    );
}

#[test]
fn context_default_writes_footer_to_stderr() {
    let assert = repository_fixture()
        .command()
        .args(["context"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("--values"),
        "stderr should mention --values; got: {stderr}"
    );
    assert!(
        stderr.contains("--expressions"),
        "stderr should mention --expressions; got: {stderr}"
    );
    assert!(
        stderr.contains("--side-effects"),
        "stderr should mention --side-effects; got: {stderr}"
    );
}

#[test]
fn context_values_writes_footer_to_stderr() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--values"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        !stderr.contains("--values"),
        "stderr should NOT mention --values when already using --values; got: {stderr}"
    );
    assert!(
        stderr.contains("--expressions"),
        "stderr should mention --expressions; got: {stderr}"
    );
    assert!(
        stderr.contains("--side-effects"),
        "stderr should mention --side-effects; got: {stderr}"
    );
}

#[test]
fn context_expressions_writes_footer_to_stderr() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--expressions"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("--values"),
        "stderr should mention --values; got: {stderr}"
    );
    assert!(
        stderr.contains("--expressions"),
        "stderr should mention --expressions; got: {stderr}"
    );
    assert!(
        stderr.contains("--side-effects"),
        "stderr should mention --side-effects; got: {stderr}"
    );
}

#[test]
fn context_side_effects_writes_footer_to_stderr() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--side-effects"])
        .assert()
        .success();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("--values"),
        "stderr should mention --values; got: {stderr}"
    );
    assert!(
        stderr.contains("--expressions"),
        "stderr should mention --expressions; got: {stderr}"
    );
    assert!(
        stderr.contains("--side-effects"),
        "stderr should mention --side-effects; got: {stderr}"
    );
}

// =====================================================================
// Phase 4 — Catalog contract tests
// =====================================================================

/// Strips ANSI SGR escape sequences so a captured table cell compares as plain
/// text. Even under `NO_COLOR` the centered `Type` column can carry a trailing
/// reset; the first cell (the canonical identifier / signature column these
/// tests parse) is otherwise clean.
fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            // Consume a CSI sequence: ESC '[' … final byte in `@`..=`~`.
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// The trimmed, de-styled first table-column cell of every box-drawing data row.
/// Header rows, wrapped continuation rows (blank first cell), and non-table
/// lines fall out. This is the column carrying each report's canonical
/// identifier (`ctx.NAME`) or signature, so duplicate, missing, or stray rows
/// are visible here even though presence-only `contains` checks would miss them.
fn first_column_cells(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut segments = line.split('│');
            segments.next()?; // discard the left-margin segment before the first border
            let cell = strip_ansi(segments.next()?).trim().to_string();
            (!cell.is_empty()).then_some(cell)
        })
        .collect()
}

/// Asserts `actual` is a permutation of `expected` — exactly one rendered row
/// per descriptor, with no missing, extra, or duplicate identifiers. Reports
/// each failure class separately so a regression is immediately diagnosable.
fn assert_one_row_each(kind: &str, expected: &[String], actual: &[String]) {
    use std::collections::BTreeMap;

    let mut want: BTreeMap<&str, usize> = BTreeMap::new();
    for id in expected {
        *want.entry(id.as_str()).or_default() += 1;
    }
    let mut got: BTreeMap<&str, usize> = BTreeMap::new();
    for id in actual {
        *got.entry(id.as_str()).or_default() += 1;
    }

    let duplicates: Vec<&str> = got
        .iter()
        .filter_map(|(&id, &count)| (count > 1).then_some(id))
        .collect();
    let missing: Vec<&str> = want.keys().filter(|id| !got.contains_key(*id)).copied().collect();
    let extra: Vec<&str> = got.keys().filter(|id| !want.contains_key(*id)).copied().collect();

    assert!(
        duplicates.is_empty() && missing.is_empty() && extra.is_empty(),
        "{kind} must render exactly one row per descriptor.\n  \
         duplicate: {duplicates:?}\n  missing: {missing:?}\n  extra: {extra:?}"
    );
}

/// Runs `claudine context <args>` at a wide terminal (200 cells) so no canonical
/// identifier wraps, then returns the rendered first-column cells.
fn context_first_column_cells(args: &[&str]) -> Vec<String> {
    let assert = repository_fixture()
        .command()
        .env("COLUMNS", "200")
        .args(args)
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    first_column_cells(&stdout)
}

/// Default report must emit exactly one row per context descriptor — no missing,
/// extra, or duplicate. A wide terminal keeps every `ctx.` identifier on one
/// line so the first column can be parsed intact.
#[test]
fn context_default_includes_every_descriptor() {
    let descriptors = darkmatter::markdown::compose::context::context_variable_descriptors();
    let expected: Vec<String> = descriptors.iter().map(|d| format!("ctx.{}", d.name)).collect();

    let actual: Vec<String> = context_first_column_cells(&["context"])
        .into_iter()
        .filter(|cell| cell.starts_with("ctx."))
        .collect();

    assert_one_row_each("default report", &expected, &actual);
}

/// Values report must emit exactly one row per context descriptor — no missing,
/// extra, or duplicate.
#[test]
fn context_values_includes_every_descriptor() {
    let descriptors = darkmatter::markdown::compose::context::context_variable_descriptors();
    let expected: Vec<String> = descriptors.iter().map(|d| format!("ctx.{}", d.name)).collect();

    let actual: Vec<String> = context_first_column_cells(&["context", "--values"])
        .into_iter()
        .filter(|cell| cell.starts_with("ctx."))
        .collect();

    assert_one_row_each("values report", &expected, &actual);
}

/// Expression report must render exactly one row per expression-function
/// descriptor. The report interleaves several tables (operators, modes,
/// truthiness, functions), so the first-column cells are filtered to the
/// signature set before asserting one row per function.
#[test]
fn context_expressions_includes_every_function() {
    let functions = darkmatter::markdown::compose::expression::expression_function_descriptors();
    let expected: Vec<String> = functions.iter().map(|f| f.signature.to_string()).collect();
    let signatures: std::collections::HashSet<&str> =
        functions.iter().map(|f| &*f.signature).collect();

    let actual: Vec<String> = context_first_column_cells(&["context", "--expressions"])
        .into_iter()
        .filter(|cell| signatures.contains(cell.as_str()))
        .collect();

    assert_one_row_each("expression report", &expected, &actual);
}

/// `code_link()` and `link()` list both overloads once each, in authored
/// order, in the alphabetical Filesystem group: the rows come from
/// darkmatter's catalog descriptors.
#[test]
fn context_expressions_lists_code_link_and_link_overloads_in_the_filesystem_group() {
    let assert = repository_fixture()
        .command()
        .env("COLUMNS", "200")
        .args(["context", "--expressions"])
        .assert()
        .success();
    let stdout = strip_ansi(&String::from_utf8_lossy(&assert.get_output().stdout));

    // A group heading is an unindented, unbordered line.
    let lines: Vec<&str> = stdout.lines().collect();
    let is_heading = |line: &str| {
        !line.is_empty() && !line.starts_with(' ') && !line.contains('│') && !line.contains('─')
    };
    let start = lines
        .iter()
        .position(|line| line.trim() == "Filesystem")
        .unwrap_or_else(|| panic!("expected a Filesystem group; got:\n{stdout}"));
    let end = lines[start + 1..]
        .iter()
        .position(|line| is_heading(line))
        .map_or(lines.len(), |offset| start + 1 + offset);
    let group = lines[start..end].join("\n");

    let signatures: Vec<String> = first_column_cells(&group)
        .into_iter()
        .filter(|cell| cell.starts_with("link(") || cell.starts_with("code_link("))
        .collect();
    assert_eq!(
        signatures,
        ["code_link(file)", "code_link(target, desc)", "link(file)", "link(target, desc)"],
        "Filesystem group:\n{group}"
    );
    assert!(
        group.contains("Creates a Markdown link"),
        "the catalog description must render; group:\n{group}"
    );
}

/// Criterion 39: the Functions section lists categories in the catalog's
/// `categories:` order and functions alphabetically within each, every
/// overload once under its canonical name. The snapshot pins the headings and
/// the signature column only, so a reworded description or example does not
/// churn it; a reordering, an added or removed overload, or an alias row does.
#[test]
fn context_expressions_function_order_snapshot() {
    let assert = repository_fixture()
        .command()
        .env("COLUMNS", "200")
        .args(["context", "--expressions"])
        .assert()
        .success();
    let stdout = strip_ansi(&String::from_utf8_lossy(&assert.get_output().stdout));

    let lines: Vec<&str> = stdout.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim() == "Functions")
        .unwrap_or_else(|| panic!("expected a Functions section; got:\n{stdout}"));
    let mut outline = String::new();
    for line in &lines[start + 1..] {
        if line.contains('│') {
            let cell = first_column_cells(line);
            if let Some(signature) = cell.first().filter(|cell| cell.as_str() != "Function") {
                outline.push_str(&format!("  {signature}\n"));
            }
        } else if !line.is_empty() && !line.starts_with(' ') && !line.contains('─') {
            outline.push_str(&format!("{}\n", line.trim()));
        }
    }
    assert!(stdout.contains('⇒'), "function examples render as `call ⇒ result`");
    insta::assert_snapshot!(outline);
}

/// More-context AC1 and AC26: every added variable appears in `claudine
/// context` and every added function in `claudine context --expressions`, and
/// `recent_commits` renders once on each side. The function returns the
/// catalog's shared `recent-commits` type, and each description names the
/// other.
#[test]
fn context_reports_list_more_context_names_once_and_no_function_row() {
    let variables = context_first_column_cells(&["context"]);
    for name in [
        "ctx.self", "ctx.last_updated", "ctx.hash", "ctx.id", "ctx.sid", "ctx.hostname",
        "ctx.tailnet", "ctx.gateway", "ctx.gateway_v6", "ctx.recent_commits",
    ] {
        let rows = variables.iter().filter(|cell| *cell == name).count();
        assert_eq!(rows, 1, "`{name}` must render exactly once in `claudine context`");
    }
    assert!(!variables.iter().any(|cell| cell.starts_with("recent_commits(")));
}

/// The functions half of the `recent_commits` pair: one launch, so neither
/// half waits on the other's process.
#[test]
fn context_expressions_list_each_signature_once_and_the_recent_commits_pair_points_both_ways() {
    let functions = context_first_column_cells(&["context", "--expressions"]);
    for signature in [
        "as_markdown(content)", "package_area(where)", "package(where)", "recent_commits(count)",
        "ipv4([filter])", "ipv6([filter])", "ping(address, [timeout])",
        "ping_under(address, timeout, [attempts])", "has_alias(name)",
        "has_binary(name_or_path)", "has_builtin_function(name)", "has_user_function(name)",
        "can_execute(name)", "has_agentic_cli(agent)",
    ] {
        let rows = functions.iter().filter(|cell| *cell == signature).count();
        assert_eq!(rows, 1, "`{signature}` must render exactly once in `claudine context --expressions`");
    }
    assert!(!functions.iter().any(|cell| cell.starts_with("ctx.recent_commits")));

    let variable = darkmatter::markdown::compose::context::context_variable_descriptors()
        .iter()
        .find(|descriptor| descriptor.name == "recent_commits")
        .unwrap();
    let function = &darkmatter::markdown::compose::expression::function_descriptors("recent_commits")[0];
    assert_eq!(&*function.returns, "recent-commits");
    assert!(function.description.contains("`ctx.recent_commits`"), "{}", function.description);
    assert!(variable.description.contains("`recent_commits(count)`"), "{}", variable.description);
}

/// Side-effects report must render exactly one row per side-effect descriptor
/// (each overloaded arity is its own row), plus the lifecycle `shell` row.
#[test]
fn context_side_effects_includes_every_capability() {
    let effects = darkmatter::effects::effect_descriptors();
    let mut expected: Vec<String> = effects.iter().map(|e| e.signature.to_string()).collect();
    expected.push(SHELL_SIGNATURE.to_string());
    let signatures: std::collections::HashSet<&str> =
        effects.iter().map(|e| e.signature).chain([SHELL_SIGNATURE]).collect();

    let actual: Vec<String> = context_first_column_cells(&["context", "--side-effects"])
        .into_iter()
        .filter(|cell| signatures.contains(cell.as_str()))
        .collect();

    assert_one_row_each("side-effects report", &expected, &actual);
}

/// The lifecycle action the side-effects report adds beside the effect catalog.
const SHELL_SIGNATURE: &str = "shell(command)";

/// The binary prints the call-form introduction and paste-ready list items.
/// Whether each example is admitted is checked in-process by the report's own
/// tests (`commands::context::tests::lifecycle_call_form`).
#[test]
fn lifecycle_call_form_side_effects_report_prints_call_examples() {
    let assert = repository_fixture()
        .command()
        .env("COLUMNS", "200")
        .args(["context", "--side-effects"])
        .assert()
        .success();
    let stdout = strip_ansi(&String::from_utf8_lossy(&assert.get_output().stdout));
    let prose = stdout.split_whitespace().collect::<Vec<_>>().join(" ");

    assert!(
        prose.contains("Capability signatures use placeholder names for their parameters; the examples show how to write each one as a call"),
        "{stdout}"
    );
    for item in ["- set(\"ready\", true)", "- ensure_file(\"new.txt\")", "- ensure_file(\"new.txt\", \"hello\")", "- |-"] {
        assert!(stdout.contains(item), "missing example `{item}`:\n{stdout}");
    }
    assert!(stdout.contains("- shell('echo ' +"), "missing the shell example:\n{stdout}");
}

/// Output ordering must be deterministic across invocations.
#[test]
fn context_deterministic_output() {
    let run = || {
        let assert = repository_fixture()
            .command()
            .args(["context"])
            .assert()
            .success();
        String::from_utf8_lossy(&assert.get_output().stdout).to_string()
    };

    let first = run();
    let second = run();
    assert_eq!(
        first, second,
        "default report output must be deterministic across invocations"
    );
}

fn assert_context_report_text(flags: &[&str]) {
    let assert = repository_fixture()
        .command()
        .arg("context")
        .args(flags)
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(!stdout.contains("## "), "report for {flags:?} contains Markdown heading syntax:\n{stdout}");
    assert!(!stdout.contains("|---|---"), "report for {flags:?} contains Markdown table separators:\n{stdout}");

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let footer = stderr.to_lowercase();
    assert!(!footer.contains("enabled"), "footer for {flags:?} claims side effects are enabled:\n{stderr}");
    assert!(!footer.contains("exempt"), "footer for {flags:?} claims side effects are allowlist-exempt:\n{stderr}");
    assert!(
        !footer.contains("configuration-free") && !footer.contains("config-free"),
        "footer for {flags:?} claims side effects are configuration-free:\n{stderr}"
    );
}

macro_rules! context_report_text_cases {
    ($($name:ident => [$($flag:literal),*];)+) => {
        $(#[test]
        fn $name() {
            assert_context_report_text(&[$($flag),*]);
        })+
    };
}

context_report_text_cases! {
    context_default_report_text => [];
    context_values_report_text => ["--values"];
    context_expressions_report_text => ["--expressions"];
    context_side_effects_report_text => ["--side-effects"];
}

/// clap must reject combined report-selection flags.
#[test]
fn context_clap_rejects_combined_flags() {
    for pair in [
        vec!["context", "--values", "--expressions"],
        vec!["context", "--values", "--side-effects"],
        vec!["context", "--expressions", "--side-effects"],
        vec!["context", "--values", "--expressions", "--side-effects"],
    ] {
        repository_fixture()
            .command()
            .args(&pair)
            .assert()
            .failure();
    }
}

// =====================================================================
// Phase 4 — Command tests
// =====================================================================

/// `--values` must include every context row, even when null/unavailable.
#[test]
fn context_values_preserves_null_rows() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--values"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    // Some variables are always present (e.g., ctx.today), others may be null.
    // The key assertion is that null rows are present, not dropped.
    assert!(
        stdout.contains("null"),
        "values report must contain at least one `null` row (unavailable values are shown, not dropped); got:\n{stdout}"
    );
}

/// F6/Spec 13: `--side-effects` must perform no side effect. The report reads
/// only static metadata, and the `EffectEngine`'s default mutation root is the
/// current directory — so any accidental filesystem effect would surface as a
/// new/changed entry under the work dir. We run with a separate sandbox `HOME`
/// (so Claudine's own logging cannot create false positives in the work dir)
/// and assert the work dir is byte-for-byte unchanged.
#[test]
fn context_side_effects_makes_no_filesystem_changes() {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if let Ok(bytes) = fs::read(&path) {
                    let rel = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                    out.insert(rel, bytes);
                }
            }
        }
        out
    }

    // The fixture already supplies the separate sandbox `HOME` this row needs.
    let fixture = CliProcessFixture::named("context-side-effects-sandbox");
    let work = fixture.cwd();
    // A sentinel the report must not touch.
    fs::write(work.join("sentinel.txt"), b"untouched").unwrap();

    let before = snapshot(work);

    fixture
        .command()
        .args(["context", "--side-effects"])
        .assert()
        .success();

    let after = snapshot(work);
    assert_eq!(
        before, after,
        "`context --side-effects` must not create, delete, or modify any file in the work dir"
    );
    // Engine construction and network attempts are not observable from a
    // filesystem snapshot; that gap is closed in-process by the unit test
    // `metadata_reports_construct_no_engine_and_attempt_no_network`, which
    // asserts Darkmatter's engine-build and network-attempt counters stay flat
    // across the render.
}

/// Side-effects report must use "capabilities" language and avoid availability claims.
#[test]
fn context_side_effects_uses_capability_language() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--side-effects"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("capabilities"),
        "side-effects report must use 'capabilities' language; got:\n{stdout}"
    );
    assert!(
        !stdout.to_lowercase().contains("available"),
        "side-effects report must not claim capabilities are 'available'; got:\n{stdout}"
    );
    assert!(
        !stdout.to_lowercase().contains("enabled"),
        "side-effects report must not claim capabilities are 'enabled'; got:\n{stdout}"
    );
}

// =====================================================================
// Narrow-terminal regression (review-3 finding 1)
// =====================================================================

/// At and above the documented minimum supported width (53 cells) every report
/// must render its catalog by wrapping with **all required columns preserved** —
/// never dropping a column and never degrading into the table planner's
/// "Table could not be rendered …" diagnostic. The spec forbids a
/// Claudine-specific narrow layout, so this asserts every required header and
/// representative content survive (not merely the absence of the diagnostic),
/// checking the whole report (full stdout). 53 is the binding floor for the
/// default and values reports; the expression and side-effect reports preserve
/// all columns below it, but are exercised here at the shared floor too.
///
/// One test per report and width, so no test waits on more than one launch.
macro_rules! width_cases {
    ($($name:ident: $width:literal, $report:ident;)+) => {
        /// `(width, report)` of every generated case.
        const WIDTH_CASES: &[(&str, &str)] = &[$(($width, stringify!($report))),+];

        mod context_reports_preserve_all_columns_at_minimum_supported_width {
            $(
                #[test]
                fn $name() {
                    super::report_keeps_every_column($width, stringify!($report));
                }
            )+
        }
    };
}

/// `(name, arguments, required headers, representative content sentinel)`.
const WIDTH_REPORTS: &[(&str, &[&str], &[&str], &str)] = &[
    ("default", &["context"], &["Property", "Type", "Description"], "ctx.today"),
    ("values", &["context", "--values"], &["Property", "Type", "Value"], "ctx.today"),
    ("expressions", &["context", "--expressions"], &["Function", "Description"], "min(a, b)"),
    ("side_effects", &["context", "--side-effects"], &["Capability", "Description", "Safety"], "ensure_file"),
];

/// 53 is the minimum supported width; 60 and 80 confirm columns persist above it.
const WIDTHS: &[&str] = &["53", "60", "80"];

width_cases! {
    default_at_53: "53", default;
    values_at_53: "53", values;
    expressions_at_53: "53", expressions;
    side_effects_at_53: "53", side_effects;
    default_at_60: "60", default;
    values_at_60: "60", values;
    expressions_at_60: "60", expressions;
    side_effects_at_60: "60", side_effects;
    default_at_80: "80", default;
    values_at_80: "80", values;
    expressions_at_80: "80", expressions;
    side_effects_at_80: "80", side_effects;
}

fn report_keeps_every_column(width: &str, report: &str) {
    let (_, args, headers, sentinel) =
        WIDTH_REPORTS.iter().find(|(name, ..)| *name == report).unwrap_or_else(|| panic!("no report named {report}"));
    let assert = repository_fixture().command().env("COLUMNS", width).args(*args).assert().success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        !stdout.contains("could not be rendered"),
        "`claudine {args:?}` at COLUMNS={width} must wrap, not emit the \
         planner width-error; got stdout:\n{stdout}"
    );
    for header in *headers {
        assert!(
            stdout.contains(header),
            "`claudine {args:?}` at COLUMNS={width} must keep the `{header}` \
             column; got stdout:\n{stdout}"
        );
    }
    assert!(
        stdout.contains(sentinel),
        "`claudine {args:?}` at COLUMNS={width} must still render catalog \
         content ({sentinel}); got stdout:\n{stdout}"
    );
}

/// The generated cases are exactly every width crossed with every report.
#[test]
fn every_width_and_report_has_a_case() {
    let expected: Vec<(&str, &str)> =
        WIDTHS.iter().flat_map(|width| WIDTH_REPORTS.iter().map(move |(name, ..)| (*width, *name))).collect();
    assert_eq!(WIDTH_CASES, expected);
}

/// The removed narrow layout silently dropped the `Type` column at some narrow
/// widths (the iteration-4 regression at `COLUMNS=35`). Dropping is now gone:
/// at any width the default report either renders a full three-column table or
/// falls back to the shared `Table` component's diagnostic — it must never emit
/// a two-column table that keeps `Property`/`Description` but omits `Type`.
///
/// This sweeps the narrow band straddling the minimum supported width and
/// asserts that *every* table header row (a line carrying `Property` and
/// `Description`) also carries `Type`. Widths below the floor produce no header
/// rows (the diagnostic, not a degraded table); widths at and above it produce
/// header rows that must keep all three columns.
#[test]
fn context_default_report_never_drops_type_column_at_any_width() {
    let mut saw_header_row = false;
    // One fixture for the whole width sweep; see the sibling sweep above.
    let fixture = repository_fixture();

    for width in ["35", "40", "45", "50", "53", "56", "60"] {
        let assert = fixture
            .command()
            .env("COLUMNS", width)
            .args(["context"])
            .assert()
            .success();

        let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
        for row in stdout
            .lines()
            .filter(|line| line.contains("Property") && line.contains("Description"))
        {
            saw_header_row = true;
            assert!(
                row.contains("Type"),
                "default report at COLUMNS={width} dropped the `Type` column; \
                 header row was:\n  {row}\n\nfull stdout:\n{stdout}"
            );
        }
    }

    assert!(
        saw_header_row,
        "expected at least one three-column header row across the swept widths; \
         the sweep proved nothing if no table ever rendered"
    );
}

/// `||` has one meaning on every surface, so the report describes no parse
/// modes: the precedence table still lists `||`, and no mode section remains.
#[test]
fn context_expressions_reports_no_parse_modes() {
    let assert = repository_fixture()
        .command()
        .args(["context", "--expressions"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    for removed in ["Interpolation vs. Condition Mode", "two modes", "fallback sugar"] {
        assert!(!stdout.contains(removed), "expression report must not describe parse modes ({removed:?}):\n{stdout}");
    }
    assert!(stdout.contains("Operator Precedence") && stdout.contains("||"), "precedence table must still list `||`:\n{stdout}");

    // Ensure there are no consecutive colon-terminated intro lines
    let lines: Vec<&str> = stdout.lines().collect();
    for window in lines.windows(2) {
        let a = window[0].trim();
        let b = window[1].trim();
        if a.ends_with(':') && b.ends_with(':') {
            panic!(
                "found consecutive colon-terminated lines:\n  {a}\n  {b}\n\nfull output:\n{stdout}"
            );
        }
    }
}

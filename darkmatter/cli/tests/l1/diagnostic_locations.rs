//! Where a human report says a finding is: the bare file, then the authored
//! line with a caret, never a written position. Each command is driven through
//! its own entry point; the data outputs keep the numbers.

use super::common::{self, fixture::CliProcessFixture};

const ENTRY: &str = "---\ntitle: x\n---\nCafé {{ upper(name }} é\n";
const MISMATCH: &str = "---\n$schema:\n  größe: number\ngröße: \"é x\"\n---\nBody\n";

struct Run {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

/// The three ways a caller ends up with plain text.
const PLAIN_MODES: [&str; 3] = ["piped", "no-color", "explicit"];

fn run_in(fixture: &CliProcessFixture, mode: &str, args: &[&str]) -> Run {
    // A capable terminal's environment, so only the mode under test turns
    // styling off.
    let mut builder = fixture.command_builder().rendering_input("TERM", "xterm-256color");
    builder = match mode {
        "no-color" => builder.rendering_input("NO_COLOR", "1"),
        _ => builder.rendering_input_removed("NO_COLOR").rendering_input("FORCE_COLOR", "1"),
    };
    let mut command = builder.build();
    command.args(args);
    if mode == "explicit" {
        // `md compose` has no plain target: `markdown` is its formatted one.
        command.args(["--output", if args[0] == "compose" { "markdown" } else { "plain" }]);
    }
    let output = command.output().expect("run md");
    Run {
        status: output.status.code(),
        stdout: String::from_utf8(output.stdout).expect("UTF-8").replace("\r\n", "\n"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8").replace("\r\n", "\n"),
    }
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Run {
    run_in(fixture, "piped", args)
}

/// The lengths of every run of blank rows in `text`.
fn blank_runs(text: &str) -> Vec<usize> {
    let mut runs = Vec::new();
    let mut blank = 0;
    for line in text.lines() {
        if line.trim().is_empty() {
            blank += 1;
        } else if blank > 0 {
            runs.push(std::mem::take(&mut blank));
        }
    }
    runs
}

fn assert_plain(name: &str, text: &str) {
    assert!(!text.contains('\x1b'), "{name} is plain: {text:?}");
    common::assert_no_written_position(text);
    assert!(!text.contains("doc.md:"), "{name} names the file alone: {text}");
}

#[test]
fn every_plain_mode_shows_the_file_alone_and_an_aligned_caret() {
    for mode in PLAIN_MODES {
        let fixture = CliProcessFixture::named("diagnostic-locations-plain");
        fixture.write_file("cwd/doc.md", ENTRY);
        fixture.write_file("cwd/render.md", "---\nstyle:\n  magin: 3\n---\n# Hé\n");
        fixture.write_file("cwd/check.md", MISMATCH);

        let composed = run_in(&fixture, mode, &["compose", "doc.md"]);
        assert_eq!(composed.status, Some(1), "{mode}: {}", composed.stderr);
        assert_plain(mode, &composed.stderr);
        assert_eq!(common::shown_sites(&composed.stderr, "doc.md", ENTRY), [(4, 6)], "{mode}: {}", composed.stderr);

        let rendered = run_in(&fixture, mode, &["render", "render.md"]);
        assert_eq!(rendered.status, Some(0), "{mode}: {}", rendered.stderr);
        assert_plain(mode, &rendered.stderr);
        assert!(rendered.stderr.contains("┃ render.md\n┃\n┃   ---\n┃   style:\n┃ ▶   magin: 3\n┃     ^^^^^^^^\n"), "{mode}: {}", rendered.stderr);

        let checked = run_in(&fixture, mode, &["schema", "validate", "check.md"]);
        assert_eq!(checked.status, Some(1), "{mode}: {}", checked.stderr);
        assert_plain(mode, &checked.stdout);
        common::assert_report_marks(&checked.stdout, MISMATCH, 4, 1);
        assert!(checked.stdout.contains("      ▶ größe: \"é x\"\n        ^^^^^^^^^^^^\n"), "one caret per character: {}", checked.stdout);
    }
}

/// A classified failure, a warning before a failure, and a reference report
/// each open with one blank row, and no two batches leave two.
#[test]
fn every_delivery_is_one_blank_row_from_what_came_before() {
    let fixture = CliProcessFixture::named("diagnostic-locations-spacing");
    fixture.write_file("cwd/doc.md", ENTRY);
    fixture.write_file("cwd/broken.md", "---\nstyle:\n  magin: 3\n---\n\n::code ./gone.rs\n");
    fixture.write_file("cwd/refs.md", "# Root\n\n[a](./gone.md)\n\n[b](./gone-too.md)\n");
    fixture.write_file("cwd/failing.md", "---\nfailure:\n  - stderr: \"cleanup ran\"\n---\n{{ upper(name }}\n");

    for args in [&["compose", "doc.md"][..], &["render", "broken.md"], &["compose", "refs.md"], &["compose", "failing.md"]] {
        let run = run(&fixture, args);
        assert!(run.stderr.starts_with('\n') && !run.stderr.starts_with("\n\n"), "{args:?}: {:?}", run.stderr);
        assert!(blank_runs(&run.stderr).iter().all(|&rows| rows == 1), "{args:?}: {}", run.stderr);
    }
}

#[test]
fn a_successful_run_prints_no_blank_row_of_its_own() {
    let fixture = CliProcessFixture::named("diagnostic-locations-quiet");
    fixture.write_file("cwd/doc.md", "---\ntitle: x\n---\nBody\n");
    for command in ["compose", "render"] {
        let run = run(&fixture, &[command, "doc.md"]);
        assert_eq!((run.status, run.stderr.as_str()), (Some(0), ""), "{command}");
    }
}

#[test]
fn a_problem_with_no_authored_place_keeps_its_file_and_explanation() {
    let fixture = CliProcessFixture::named("diagnostic-locations-absent");
    fixture.write_file("cwd/shape.yaml", "$schema:\n  title: string(required)\n");
    fixture.write_file("cwd/doc.md", "---\n$schema: ./shape.yaml\nname: x\n---\nBody\n");

    let checked = run(&fixture, &["schema", "validate", "doc.md"]);
    assert_eq!(checked.status, Some(1), "{}", checked.stderr);
    assert!(checked.stdout.contains("doc.md failed schema validation:\n    - title is a required property\n"), "{}", checked.stdout);
    assert!(!checked.stdout.contains('▶') && !checked.stdout.contains('^'), "nothing authored to mark: {}", checked.stdout);
    assert_plain("missing", &checked.stdout);
}

/// A missing property is shown where it was declared or at the mapping that
/// lacks it, not at the mapping's first line; a list problem shows its item.
#[test]
fn a_nested_problem_marks_the_line_that_proves_it() {
    let fixture = CliProcessFixture::named("diagnostic-locations-nested");
    let declared = "---\nname: x\n$schema:\n  name: string\n  title: string(required)\n---\nBody\n";
    let items = "$schema:\n  tags: number[]\n  who: \"{ id: number(required), at: string }\"\ntags:\n  - 1\n  - é\nwho:\n  at: x\n";
    fixture.write_file("cwd/doc.md", declared);
    fixture.write_file("cwd/items.yaml", items);

    let document = run(&fixture, &["schema", "validate", "doc.md"]);
    common::assert_report_marks(&document.stdout, declared, 5, 3);
    assert_eq!(document.stdout.matches('▶').count(), 1, "{}", document.stdout);

    let data = run(&fixture, &["schema", "validate", "items.yaml"]);
    assert_eq!(data.status, Some(1), "{}", data.stderr);
    common::assert_report_marks(&data.stdout, items, 6, 5);
    assert!(data.stdout.contains("      ▶ who:\n"), "the mapping that lacks `id`: {}", data.stdout);
    assert_eq!(data.stdout.matches('▶').count(), 2, "{}", data.stdout);
}

/// The validation report as Markdown and HTML: path links with no position,
/// and the excerpt as a code block, its caret range marked only in HTML.
#[test]
fn the_portable_validation_report_links_files_and_blocks_excerpts() {
    let fixture = CliProcessFixture::named("diagnostic-locations-portable");
    let doc = fixture.write_file("cwd/doc.md", MISMATCH);
    let duplicate = "a: é\nb: 2\na: 3\n";
    fixture.write_file("cwd/dup.yaml", duplicate);

    let markdown = run(&fixture, &["schema", "validate", "doc.md", "dup.yaml", "--output", "markdown"]);
    assert_eq!(markdown.status, Some(1), "{}", markdown.stderr);
    let text = &markdown.stdout;
    common::assert_no_written_position(text);
    assert!(!text.contains("file://") && !text.contains('▶') && !text.contains("^^"), "{text}");
    assert!(text.contains("```yaml\n    größe: \"é x\"\n    ```"), "{text}");
    assert!(text.contains("related: the key is first written here") && text.contains("    a: é\n") && text.contains("    a: 3\n"), "{text}");
    let targets: Vec<&str> = text.split("](").skip(1).filter_map(|rest| rest.split(')').next()).collect();
    assert_eq!(targets.len(), 2, "one link per file: {text}");
    for (target, file) in targets.iter().zip(["doc.md", "dup.yaml"]) {
        assert!(target.ends_with(file) && !target.contains(['#', '?']), "{target}");
    }

    let html = run(&fixture, &["schema", "validate", "doc.md", "--output", "html"]);
    assert_eq!(html.status, Some(1), "{}", html.stderr);
    assert_eq!(html.stdout.matches("<mark class=\"excerpt-highlight\">").count(), 1, "{}", html.stdout);
    let href = html.stdout.split("<a href=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("a file link");
    assert!(href.ends_with("doc.md") && !href.contains(['#', '?']), "{href}");
    assert!(!html.stdout.contains(&format!("{}:", doc.display())), "{}", html.stdout);
}

/// The portable reference report keeps the heading a finding is under.
#[test]
fn the_portable_reference_report_keeps_heading_fragments() {
    let fixture = CliProcessFixture::named("diagnostic-locations-references");
    fixture.write_file("cwd/doc.md", "# Root\n\n## Part\n\n[gone](./gone.md)\n");

    let markdown = run(&fixture, &["validate", "refs", "doc.md", "--output", "markdown"]);
    assert_eq!(markdown.status, Some(1), "{}", markdown.stderr);
    assert!(markdown.stdout.contains("doc.md#part)"), "{}", markdown.stdout);
    common::assert_no_written_position(&markdown.stdout);

    for args in [&["validate", "refs", "doc.md", "--output", "html"][..], &["graph", "doc.md", "--validate", "--output", "html"]] {
        let html = run(&fixture, args);
        assert_eq!(html.status, Some(1), "{args:?}: {}", html.stderr);
        assert!(html.stdout.contains("doc.md#part\""), "{args:?}: {}", html.stdout);
        assert_eq!(html.stdout.matches("<mark class=\"excerpt-highlight\">").count(), 1, "{args:?}: {}", html.stdout);
    }
}

/// No `md` report or code output links a stylesheet for its code, so every
/// code block brings the panel its syntax colors were chosen for.
#[test]
fn html_code_outside_a_rendered_document_carries_its_panel() {
    let fixture = CliProcessFixture::named("diagnostic-locations-panels");
    fixture.write_file("cwd/refs.md", "# Notes\n\nSee [guide](./missing.md) before running this tool.\n\nThe end.\n");
    // The marked item leaves its list marker as unmarked context.
    fixture.write_file("cwd/items.yaml", "$schema:\n  tags: number[]\ntags:\n  - 1\n  - x\n");
    fixture.write_file("cwd/detect.md", "---\ntitle: x\n---\nBody\n");

    for (args, status, panels) in [
        (&["validate", "refs", "refs.md"][..], 1, 1),
        (&["graph", "refs.md"], 0, 1),
        (&["graph", "refs.md", "--validate"], 1, 2),
        (&["schema", "validate", "items.yaml"], 1, 1),
        (&["schema", "detect", "detect.md"], 0, 1),
        (&["code-block", "a: 1", "--language", "yaml"], 0, 1),
    ] {
        let run = run(&fixture, &[args, &["--output", "html"]].concat());
        assert_eq!(run.status, Some(status), "{args:?}: {}", run.stderr);
        let tags: Vec<&str> = run.stdout.split("<div class=\"code-block").skip(1).filter_map(|rest| rest.split('>').next()).collect();
        assert_eq!(tags.len(), panels, "{args:?}: {}", run.stdout);
        for tag in tags {
            assert!(tag.contains(" style=\"background-color: #") && tag.contains("; color: #"), "{args:?}: {tag}");
        }
    }
}

/// Reads one data output into JSON, whatever its spelling.
fn data(target: &str, text: &str) -> serde_json::Value {
    match target {
        "json" => serde_json::from_str(text).expect("JSON"),
        "yaml" => serde_yaml_ng::from_str(text).expect("YAML"),
        _ => serde_json::to_value(toml::from_str::<toml::Value>(text).expect("TOML")).expect("a value"),
    }
}

#[test]
fn every_data_output_keeps_the_numeric_position() {
    let fixture = CliProcessFixture::named("diagnostic-locations-data");
    fixture.write_file("cwd/doc.md", ENTRY);
    fixture.write_file("cwd/check.md", MISMATCH);
    for target in ["json", "yaml", "toml"] {
        let composed = run(&fixture, &["compose", "doc.md", "--output", target]);
        assert_eq!((composed.status, composed.stderr.as_str()), (Some(1), ""), "{target}");
        let envelope = data(target, &composed.stdout);
        assert_eq!(envelope["outcome"], "failure", "{target}: {envelope:#}");
        let location = &envelope["diagnostics"][0]["location"];
        assert_eq!((location["line"].as_u64(), location["column"].as_u64()), (Some(4), Some(6)), "{target}: {envelope:#}");

        let checked = run(&fixture, &["schema", "validate", "check.md", "--output", target]);
        assert_eq!((checked.status, checked.stderr.as_str()), (Some(1), ""), "{target}");
        let problem = data(target, &checked.stdout)["files"][0]["problems"][0].clone();
        // `größe: ` is seven characters and nine bytes; the column counts bytes.
        assert_eq!((problem["line"].as_u64(), problem["column"].as_u64()), (Some(4), Some(10)), "{target}: {problem:#}");
        assert!(problem.get("excerpt").is_none(), "display evidence stays out of the record: {problem:#}");
    }
}

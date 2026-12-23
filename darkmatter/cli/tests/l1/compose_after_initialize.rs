//! A lifecycle `md compose` checks the state composition uses after
//! `initialize`, never the document's values from before it ran.
//!
//! One table sweeps what `initialize` does (mutation) × where the document
//! reads the target (construct) × which file exists × the allowance. The
//! oracle is composition itself: the reference check must report exactly the
//! target composition reads, count it once, and never report the other one.
//!
//! What composition reads after `initialize`:
//!
//! - a `set` value is data over the document's own value, so the new target;
//! - a frontmatter rewrite of the document itself (`set_frontmatter`)
//!   changes what later lifecycle actions read, not the document composition
//!   composes, so the authored target;
//! - a file `initialize` creates or appends to is on disk when it is read.

use crate::common::CliProcessFixture;

/// What `initialize` does before the checks run.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mutation {
    /// `set: { target: ./new.md }`.
    Set,
    /// `set_frontmatter` of the document's own `target` to `./new.md`.
    RewriteOwnFrontmatter,
    /// `ensure_file` creates `./old.md`.
    CreateFile,
    /// `append_line` adds a line to `./old.md`.
    AppendToFile,
    /// Control: `set` of an unrelated key.
    Unrelated,
    /// Control: no `initialize` at all (and so no lifecycle run).
    None,
}

/// Where the document reads `target`.
#[derive(Clone, Copy, Debug)]
enum Construct {
    File,
    Code,
    Prologue,
    Epilogue,
}

/// Which of the two targets exists before the run.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Present {
    Old,
    New,
}

impl Mutation {
    fn stack(self) -> &'static str {
        match self {
            Self::Set => "initialize:\n  - set: {target: ./new.md}\n",
            Self::RewriteOwnFrontmatter => "initialize:\n  - set_frontmatter: [doc.md, target, ./new.md]\n",
            Self::CreateFile => "initialize:\n  - ensure_file: [old.md, \"OLD-CREATED\"]\n",
            Self::AppendToFile => "initialize:\n  - append_line: [old.md, \"OLD-APPENDED\"]\n",
            Self::Unrelated => "initialize:\n  - set: {other: ./new.md}\n",
            Self::None => "",
        }
    }

    /// The target composition reads.
    fn read(self) -> &'static str {
        match self {
            Self::Set => "new",
            _ => "old",
        }
    }

    /// Whether the target composition reads exists when it is read.
    fn read_exists(self, present: Present) -> bool {
        match self {
            Self::Set => present == Present::New,
            // `ensure_file` creates the absent file; an `append_line` does too.
            Self::CreateFile | Self::AppendToFile => true,
            _ => present == Present::Old,
        }
    }
}

fn document(mutation: Mutation, construct: Construct) -> String {
    let (section, body) = match construct {
        Construct::File => (String::new(), "::file {{ target }}\n"),
        Construct::Code => (String::new(), "::code {{ target }}\n"),
        Construct::Prologue => ("prologue: \"{{ target }}\"\n".to_string(), ""),
        Construct::Epilogue => ("epilogue: \"{{ target }}\"\n".to_string(), ""),
    };
    format!("---\n{}target: ./old.md\n{section}---\nVisible.\n\n{body}", mutation.stack())
}

struct Run {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

fn compose(test: &str, mutation: Mutation, construct: Construct, present: Present, args: &[&str]) -> Run {
    let fixture = CliProcessFixture::named(test);
    let path = fixture.write_file("cwd/doc.md", &document(mutation, construct));
    match present {
        Present::Old => fixture.write_file("cwd/old.md", "OLD\n"),
        Present::New => fixture.write_file("cwd/new.md", "NEW\n"),
    };
    let output = fixture.command_builder().plain_terminal(80, 40).build().arg("compose").args(args).arg(&path).output().unwrap();
    Run {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The invariant for one row, under both allowances.
fn assert_row(mutation: Mutation, construct: Construct, present: Present) {
    let read = mutation.read();
    let other = if read == "new" { "old" } else { "new" };
    let exists = mutation.read_exists(present);
    let label = format!("{mutation:?} × {construct:?} × {present:?}");
    let name = format!("after-init-{mutation:?}-{construct:?}-{present:?}").to_lowercase();

    let run = compose(&format!("{name}-default"), mutation, construct, present, &[]);
    if exists {
        assert_eq!(run.status, Some(0), "{label}: {}", run.stderr);
        assert!(run.stdout.contains(&read.to_uppercase()), "{label}: composes `{read}.md`: {}", run.stdout);
        assert!(!run.stderr.contains("./old.md") && !run.stderr.contains("./new.md"), "{label}: {}", run.stderr);
    } else {
        assert_eq!(run.status, Some(1), "{label}: {}", run.stderr);
        assert!(run.stderr.contains(&format!("./{read}.md")), "{label}: refuses `{read}.md`: {}", run.stderr);
        // The excerpt's context lines show the frontmatter as written, which
        // holds the other target; only the entry's own text is judged.
        let entry: String = run.stderr.lines().filter(|line| !line.trim_start().starts_with("┃   ")).collect::<Vec<_>>().join("\n");
        assert!(!entry.contains(&format!("./{other}.md")), "{label}: never names `{other}.md`: {}", run.stderr);
        assert!(run.stderr.contains("0 ok, 1 broken"), "{label}: counts the read target once: {}", run.stderr);
    }

    let run = compose(
        &format!("{name}-allowed"),
        mutation,
        construct,
        present,
        &["--allow", "missing-transclusions", "--output", "json"],
    );
    assert_eq!(run.status, Some(0), "{label}: {}", run.stdout);
    let envelope: serde_json::Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    let summary = &envelope["summary"];
    let broken = summary["broken"].as_u64().unwrap_or(0);
    assert_eq!(broken, u64::from(!exists), "{label}: {summary}");
    let diagnostics = envelope["diagnostics"].as_array().cloned().unwrap_or_default();
    let naming = |target: &str| diagnostics.iter().filter(|row| row.to_string().contains(&format!("{target}.md"))).count();
    assert_eq!(naming(other), 0, "{label}: no row names `{other}.md`: {diagnostics:#?}");
    assert_eq!(naming(read), usize::from(!exists), "{label}: one row per missing occurrence: {diagnostics:#?}");
}

const MUTATIONS: [Mutation; 6] = [
    Mutation::Set,
    Mutation::RewriteOwnFrontmatter,
    Mutation::CreateFile,
    Mutation::AppendToFile,
    Mutation::Unrelated,
    Mutation::None,
];

/// One test per `MUTATIONS` row and file state, so a construct's rows run in
/// parallel. Each test is two compose runs (the default and the allowed
/// report), each in its own fixture because `RewriteOwnFrontmatter`,
/// `CreateFile`, and `AppendToFile` change the files they run against.
macro_rules! mutation_rows {
    ($construct:expr; $($old:ident, $new:ident: $mutation:expr,)*) => {
        $(
            #[test]
            fn $old() {
                assert_row($mutation, $construct, Present::Old);
            }

            #[test]
            fn $new() {
                assert_row($mutation, $construct, Present::New);
            }
        )*

        pub(super) const ROWS: &[Mutation] = &[$($mutation),*];
    };
}

macro_rules! constructs {
    ($($name:ident: $construct:expr;)*) => {
        $(
            mod $name {
                use super::*;

                mutation_rows! {
                    $construct;
                    set_old_present, set_new_present: Mutation::Set,
                    rewrite_own_frontmatter_old_present, rewrite_own_frontmatter_new_present: Mutation::RewriteOwnFrontmatter,
                    create_file_old_present, create_file_new_present: Mutation::CreateFile,
                    append_to_file_old_present, append_to_file_new_present: Mutation::AppendToFile,
                    unrelated_old_present, unrelated_new_present: Mutation::Unrelated,
                    none_old_present, none_new_present: Mutation::None,
                }
            }
        )*

        const GENERATED: &[(&str, &[Mutation])] = &[$((stringify!($name), $name::ROWS)),*];
    };
}

constructs! {
    a_file_directive_reads_the_post_initialize_target: Construct::File;
    a_code_directive_reads_the_post_initialize_target: Construct::Code;
    a_prologue_reads_the_post_initialize_target: Construct::Prologue;
    an_epilogue_reads_the_post_initialize_target: Construct::Epilogue;
}

/// A `MUTATIONS` row without a generated test would never run. Every row
/// generates both file states, so the row list covers them.
#[test]
fn every_mutation_has_a_generated_test_for_every_construct() {
    for (construct, rows) in GENERATED {
        assert_eq!(*rows, MUTATIONS, "{construct}: add the row to `constructs!`");
    }
}

/// R24-F4.3: an assignment that empties a section or turns a block's
/// condition false removes the occurrence from the check, as from
/// composition; the authored control keeps it.
#[test]
fn an_assignment_that_removes_an_inclusion_removes_its_check() {
    let cases = [
        ("section", "initialize:\n  - set: {prologue: []}\nprologue: ./gone.md\n", "", 0),
        ("section-control", "prologue: ./gone.md\ninitialize:\n  - info: x\n", "", 1),
        ("block", "initialize:\n  - set: {emit: false}\nemit: true\n", "::block when=\"emit\"\n::file ./gone.md\n::end-block\n", 0),
        ("block-control", "initialize:\n  - set: {other: false}\nemit: true\n", "::block when=\"emit\"\n::file ./gone.md\n::end-block\n", 1),
    ];
    for (name, frontmatter, body, broken) in cases {
        let fixture = CliProcessFixture::named(&format!("after-init-removes-{name}"));
        let path = fixture.write_file("cwd/doc.md", &format!("---\n{frontmatter}---\nVisible.\n\n{body}"));
        let output = fixture
            .command_builder()
            .plain_terminal(80, 40)
            .build()
            .args(["compose", "--allow", "missing-transclusions", "--output", "json"])
            .arg(&path)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let envelope: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
        assert_eq!(output.status.code(), Some(0), "{name}: {stdout}");
        assert_eq!(envelope["summary"]["broken"].as_u64().unwrap_or(0), broken, "{name}: {stdout}");
        assert!(envelope["document"].as_str().unwrap_or_default().contains("Visible."), "{name}: {stdout}");
    }
}

/// R24-F2.3: a finding about a section `initialize` assigned has no position
/// in the document and names the `set` action, in the reference report and in
/// the combined report a pending command's stop prints.
#[test]
fn an_assigned_section_is_cited_as_the_set_in_every_report() {
    for key in ["prologue", "epilogue"] {
        for (name, body) in [("report", "Visible.\n"), ("combined", "::shell echo hi\n")] {
            let fixture = CliProcessFixture::named(&format!("after-init-supplier-{name}-{key}"));
            fixture.write_file("cwd/old.md", "OLD\n");
            let path = fixture.write_file(
                "cwd/doc.md",
                &format!("---\ninitialize:\n  - set: {{{key}: ./clip.md}}\n{key}: ./old.md\n---\n{body}"),
            );
            let output = fixture.command_builder().plain_terminal(80, 40).build().args(["compose", "--output", "json"]).arg(&path).output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let envelope: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
            assert_eq!(output.status.code(), Some(1), "{key} {name}: {envelope}");
            let rows: Vec<_> = envelope["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["code"] == "transclude/missing-file")
                .collect();
            let [row] = rows.as_slice() else { panic!("{key} {name}: {envelope}") };
            assert_eq!((&row["detail"]["supplier"], &row["detail"]["supplier_event"]), (&"lifecycle_set".into(), &"initialize".into()), "{key} {name}: {row}");
            let message = row["message"].as_str().unwrap().replace('\\', "");
            assert!(message.contains("The reference came from a `set` action in the `initialize` event, not from the document."), "{key} {name}: {row}");
            assert!(row["location"]["line"].is_null() && row["span"].is_null(), "{key} {name}: {row}");
        }
    }
}

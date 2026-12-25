//! A caller's `$schema` replaces the authored one whole, as composition
//! applies it, so the launch check, the dry run, and the real run all judge
//! the document by it: an authored declaration it replaces is never loaded.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

const ACCEPTING: &str = r#"{"$schema": {"kind": "string"}}"#;
const REFUSING: &str = r#"{"$schema": {"kind": "number(required)"}}"#;

/// Runs `args` over a document whose authored `$schema` cannot be prepared,
/// and returns the exit code, whether the provider launched, and the output.
fn run(name: &str, document: &str, args: &[&str]) -> (Option<i32>, bool, String) {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fs::write(fixture.cwd().join("doc.md"), document).unwrap();
    let marker = fixture.cwd().join("provider-launched.txt");
    let output = fixture.command().env("PROVIDER_MARKER", &marker).args(args).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        strip_ansi(&String::from_utf8_lossy(&output.stderr))
    );
    (output.status.code(), marker.exists(), text)
}

fn broken(extra: &str) -> String {
    format!("---\nagent: goose\n$schema:\n  kind: nosuchtype\nkind: a\n{extra}---\nKind {{{{ kind }}}}.\n")
}

#[test]
fn an_accepting_override_replaces_a_schema_that_cannot_be_prepared() {
    let routes = [("compose", String::new()), ("sequence", "sequence:\n  - name: body\n".to_string())];
    std::thread::scope(|scope| {
        for (command, extra) in &routes {
            scope.spawn(move || {
                let document = broken(extra);
                let name = format!("schema-override-{command}");
                let (code, launched, text) =
                    run(&format!("{name}-dry"), &document, &[command, "doc.md", "--set", ACCEPTING, "--dry-run", "--json"]);
                assert_eq!((code, launched), (Some(0), false), "{text}");
                let (code, launched, text) = run(&format!("{name}-live"), &document, &[command, "doc.md", "--set", ACCEPTING]);
                assert_eq!((code, launched), (Some(0), true), "{text}");
            });
        }
    });
}

#[test]
fn a_refusing_override_gives_its_own_verdict_and_no_override_gives_the_authored_one() {
    let document = broken("");
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for dry in [true, false] {
                let mut args = vec!["compose", "doc.md", "--set", REFUSING];
                if dry {
                    args.extend(["--dry-run", "--json"]);
                }
                let (code, launched, text) = run(&format!("schema-override-refusing-{dry}"), &document, &args);
                assert_eq!((code, launched), (Some(if dry { 2 } else { 1 }), false), "{text}");
                // The displaced authored declaration is never a finding. A live entry may show it
                // only as an unmarked neighbor of the marked value.
                assert!(text.contains("is not of type") && !text.contains("schema/unknown"), "{text}");
                assert!(!text.lines().any(|line| line.contains('▶') && line.contains("nosuchtype")), "{text}");
            }
        });
        scope.spawn(|| {
            let (code, launched, text) =
                run("schema-override-absent", &document, &["compose", "doc.md", "--dry-run", "--json"]);
            assert_eq!((code, launched), (Some(2), false), "{text}");
            let report: serde_json::Value = serde_json::from_str(&text).expect("the dry run is a JSON report");
            let error = report["diagnostics"].as_array().unwrap().iter()
                .find(|error| error["code"] == "schema/unknown").expect("the authored schema is unknown");
            assert_eq!(error["detail"]["name"], "nosuchtype", "{text}");
            assert_eq!(error["detail"]["property"], "kind", "{text}");
            assert_eq!(error["location"]["line"], 4, "{text}");
            assert_eq!(error["location"]["column"], 3, "{text}");
            assert_eq!(report["summary"]["errors"], 1, "{text}");
        });
    });
}

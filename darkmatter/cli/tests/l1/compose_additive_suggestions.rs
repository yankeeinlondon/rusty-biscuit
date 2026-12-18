//! `md compose` of a document only an additive registered member types:
//! the member's `suggest(...)` slot only advises, so it never stops the
//! document, whichever pass meets it (the reference check, which never
//! asks, or composition).
//!
//! The `acme` host is installed in the fixture home with a member shaped
//! like Claudine's `blast-radius` one, and registered there.

use crate::common;
use crate::host_fixtures::Bundle;

use common::CliProcessFixture;
use serde_json::Value;

const MEMBER: &str = "schemas/blast-radius.yaml";

/// Claudine's published `blast-radius` member, as installed.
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

fn registered(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for (file, text) in Bundle::acme().with_file(MEMBER, TEMPLATE_TRIGGER).files_with_manifest() {
        fixture.write_file(format!("home/.acme/{file}"), &text);
    }
    fixture.write_file("home/.darkmatter.yaml", "register:\n  - ./.acme/darkmatter-host.yaml\n");
    fixture
}

#[test]
fn a_blast_radius_only_document_composes() {
    let fixture = registered("additive-suggestions-compose");
    fixture.write_file("cwd/radius.md", "---\ntitle: Radius\nblast-radius:\n  - src/lib.rs\n---\n# {{ title }}\n");
    let output = fixture.command().args(["compose", "radius.md", "--output", "json"]).output().expect("md runs");
    let value: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert!(output.status.success(), "{value:#}\n{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(value["outcome"], "success", "{value:#}");
    assert!(value["document"].as_str().is_some_and(|text| text.contains("# Radius")), "{value:#}");

    fixture.write_file("cwd/wrong.md", "---\nblast-radius: 3\n---\nBody\n");
    let output = fixture.command().args(["compose", "wrong.md", "--output", "json"]).output().expect("md runs");
    assert!(!output.status.success(), "the member's type still judges a wrong value");
}

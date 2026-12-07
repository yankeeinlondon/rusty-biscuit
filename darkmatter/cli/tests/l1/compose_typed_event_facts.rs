//! `md compose` reports Darkmatter's own refusals with typed facts: the
//! record's `detail` names the broken rule and its operands as tokens, and
//! the catalog template writes every sentence of the message. No sentence
//! Darkmatter generated is quoted back as a parser's or validator's words.

use crate::common::CliProcessFixture;
use serde_json::Value;

/// Detail names that quote someone's sentence; none may carry Darkmatter's own.
const QUOTATIONS: [&str; 4] = ["parser_message", "validator_message", "description", "provider_message"];

/// The one record `document` produces under `code`, as data and as shown.
fn refused(name: &str, document: &str, code: &str) -> (Value, String) {
    refused_with(name, document, &[], code)
}

/// [`refused`] with `arguments` after the document.
fn refused_with(name: &str, document: &str, arguments: &[&str], code: &str) -> (Value, String) {
    let fixture = CliProcessFixture::named(name);
    fixture.write_file("cwd/doc.md", document);
    fixture.write_file("cwd/other.md", "other\n");
    let data = fixture.command().args(["compose", "doc.md"]).args(arguments).args(["--output", "json"]).output().expect("md runs");
    let value: Value = serde_json::from_slice(&data.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&data.stdout)));
    let record = value["diagnostics"].as_array().expect("diagnostics").iter().find(|record| record["code"] == code)
        .unwrap_or_else(|| panic!("no {code} record: {value:#}")).clone();
    for name in QUOTATIONS {
        assert!(record["detail"].get(name).is_none(), "{code} quotes its own sentence as {name}: {record:#}");
    }
    let human = fixture.command().args(["compose", "doc.md"]).args(arguments).env("NO_COLOR", "1").output().expect("md runs");
    let shown = crate::common::unwrapped(&String::from_utf8_lossy(&human.stderr));
    assert!(shown.contains(&format!("({code})")), "{shown}");
    assert!(!shown.contains("reported:"), "the message quotes no parser: {shown}");
    (record, shown)
}

#[track_caller]
fn assert_facts(record: &Value, facts: &[(&str, &str)]) {
    for (name, value) in facts {
        assert_eq!(record["detail"][name], *value, "{name}: {record:#}");
    }
}

#[test]
fn an_unfinished_expression_sends_the_syntax_token() {
    let (record, shown) = refused("typed-expression", "---\ntitle: Top\n---\nBefore.\n{{ 1 + }}\nAfter.\n", "expression/malformed");
    assert_facts(&record, &[("reason", "parse"), ("syntax", "unexpected_end"), ("expression", "1 +")]);
    assert!(shown.contains("ends early") && shown.contains("Complete it"), "{shown}");
}

#[test]
fn a_directive_without_a_target_sends_the_failure_token() {
    let (record, shown) = refused("typed-directive", "---\ntitle: Top\n---\nBefore.\n::toc-linking\nAfter.\n", "directive/malformed");
    assert_facts(&record, &[("reason", "parse_directive"), ("failure", "missing_target"), ("directive", "toc-linking")]);
    assert!(shown.contains("names nothing to act on"), "{shown}");
}

#[test]
fn stray_text_on_a_collection_line_sends_what_was_found() {
    let document = "---\ntitle: Top\nitems: [1, 2]\n---\nBefore.\n::map items bad\n- {{ i }}\n::end-map\nAfter.\n";
    let (record, shown) = refused("typed-collection", document, "directive/malformed");
    assert_facts(&record, &[("reason", "malformed_region"), ("failure", "unexpected_text"), ("found", "bad")]);
    assert!(shown.contains("`bad` has no place on this line"), "{shown}");
}

#[test]
fn a_scalar_lifecycle_event_sends_the_shape_rule_and_type() {
    let (record, shown) = refused("typed-lifecycle", "---\ntitle: Top\ninitialize: 42\n---\nBody.\n", "lifecycle/invalid-type");
    assert_facts(&record, &[("reason", "stack_invalid_shape"), ("rule", "stack_type"), ("actual_type", "number"), ("property", "initialize")]);
    assert!(shown.contains("and a number is written") && shown.contains("Write the event as a list"), "{shown}");
}

/// The two option warnings and the empty `::file-links` once rendered the
/// literal preparation fallback because their `reason` was a sentence.
#[test]
fn directive_warnings_send_tokens_the_template_can_word() {
    for (name, body, directive) in [("typed-block-option", "::block when=\"true\" bogus=1\nx\n::end-block\n", "block"), ("typed-file-option", "::file ./other.md bogus=1\n", "file")] {
        let (record, shown) = refused(name, &format!("---\ntitle: Top\n---\n{body}"), "directive/invalid-option");
        assert_facts(&record, &[("reason", "unknown_option"), ("directive", directive), ("option", "bogus")]);
        assert!(shown.contains(&format!("`bogus` is not an option of `{directive}`")), "{shown}");
    }
    let (record, shown) = refused("typed-file-links", "---\ntitle: Top\n---\n::file-links ./nope\nOther.\n", "transclude/missing");
    assert_facts(&record, &[("reason", "no_matches"), ("directive", "file-links"), ("reference", "./nope")]);
    assert!(shown.contains("matched no files for `./nope`"), "{shown}");
}

/// Two type-grammar failures with different repairs differ in facts and in
/// the sentence, and neither is the grammar's own message quoted back.
#[test]
fn a_schema_type_grammar_failure_sends_the_rule_and_its_operands() {
    let document = |definition: &str| format!("---\n$schema:\n  count: {definition}\n---\nBody.\n");
    let (unknown, shown) = refused("typed-schema-option", &document("number(mni(1))"), "schema/malformed");
    assert_facts(&unknown, &[("reason", "grammar"), ("grammar", "unknown_option"), ("option", "mni"), ("property", "count")]);
    assert!(shown.contains("`mni` is not a constraint") && shown.contains("Correct its spelling or remove it"), "{shown}");
    assert!(!shown.contains("unknown constraint"), "the grammar's own sentence is not shown: {shown}");

    let (unclosed, shown) = refused("typed-schema-unclosed", &document("number(min(1)"), "schema/malformed");
    assert_facts(&unclosed, &[("reason", "grammar"), ("grammar", "unclosed"), ("construct", "constraint_list")]);
    assert_eq!(unclosed["detail"]["expected"], serde_json::json!([")"]), "{unclosed:#}");
    assert!(shown.contains("opened and never closed") && shown.contains("a constraint list"), "{shown}");
    assert!(!shown.contains("unterminated"), "the grammar's own sentence is not shown: {shown}");
    assert_ne!(unknown["message"], unclosed["message"]);
}

/// A number the frontmatter loader refuses reaches `md compose` as a rule
/// and the number as written, in JSON and on the terminal.
#[test]
fn a_frontmatter_number_the_loader_refuses_sends_the_rule_and_the_number() {
    let (inexact, shown) = refused("typed-number-inexact", "---\nn: 9007199254740993\n---\nBody.\n", "frontmatter/malformed");
    assert_facts(&inexact, &[("reason", "yaml_syntax"), ("rule", "number_inexact"), ("number", "9007199254740993")]);
    assert!(shown.contains("cannot be held exactly") && shown.contains("9007199254740993"), "{shown}");

    let (infinite, shown) = refused("typed-number-infinite", "---\nn: .inf\n---\nBody.\n", "frontmatter/malformed");
    assert_facts(&infinite, &[("reason", "yaml_syntax"), ("rule", "number_not_finite"), ("number", ".inf")]);
    assert!(shown.contains("is not finite"), "{shown}");
    assert_ne!(inexact["message"], infinite["message"]);
}

/// A value a setter supplied is named by the `via` token, and the validator's
/// quoted words stop where the validator stopped.
#[test]
fn a_setter_supplied_value_is_named_by_token_not_in_the_quotation() {
    let fixture = CliProcessFixture::named("typed-setter-supplier");
    fixture.write_file("cwd/doc.md", "---\n$schema:\n  count: number\ncount: 3\n---\nBody.\n");
    let record = |arguments: &[&str]| {
        let data = fixture.command().args(arguments).output().expect("md runs");
        let value: Value = serde_json::from_slice(&data.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&data.stdout)));
        value["diagnostics"].as_array().expect("diagnostics").iter().find(|record| record["code"] == "parameters/invalid-type")
            .unwrap_or_else(|| panic!("no parameters/invalid-type record: {value:#}")).clone()
    };
    let supplied = record(&["compose", "doc.md", "count=abc", "--output", "json"]);
    assert_facts(&supplied, &[("via", "setter"), ("property", "/count"), ("setter_argument", "count=abc")]);
    let quoted = supplied["detail"]["validator_message"].as_str().expect("the validator's words");
    assert!(!quoted.contains("setter") && !quoted.contains("came from"), "{quoted}");
    let human = fixture.command().args(["compose", "doc.md", "count=abc"]).env("NO_COLOR", "1").output().expect("md runs");
    let shown = crate::common::unwrapped(&String::from_utf8_lossy(&human.stderr));
    assert!(shown.contains("The value comes from a setter") && shown.contains("The setter was written as `count=abc`"), "{shown}");

    fixture.write_file("cwd/doc.md", "---\n$schema:\n  count: number\ncount: abc\n---\nBody.\n");
    let authored = record(&["compose", "doc.md", "--output", "json"]);
    assert_facts(&authored, &[("via", "frontmatter")]);
    assert_eq!(authored["detail"]["validator_message"], supplied["detail"]["validator_message"]);
    assert_ne!(authored["message"], supplied["message"]);
}

/// A failing expression or a missing section file a setter supplied names the
/// setter by token and argument; the same failure the document wrote names
/// no supplier, and the two messages differ.
#[test]
fn a_supplied_expression_and_section_name_their_supplier_by_token() {
    let document = "---\ntitle: Top\n---\nBody.\n";
    let (supplied, shown) = refused_with("typed-supplied-expression", document, &["title={{ 1 + }}"], "expression/malformed");
    assert_facts(&supplied, &[("supplier", "setter"), ("setter_argument", "title={{ 1 + }}"), ("property", "title"), ("via", "frontmatter")]);
    assert!(shown.contains("The value of `title` came from the setter `title={{ 1 + }}`, not from the document."), "{shown}");
    let (authored, _) = refused("typed-authored-expression", "---\ntitle: \"{{ 1 + }}\"\n---\nBody.\n", "expression/malformed");
    assert!(authored["detail"].get("supplier").is_none() && authored["detail"].get("setter_argument").is_none(), "{authored:#}");
    assert_ne!(supplied["message"], authored["message"]);

    let (section, shown) = refused_with("typed-supplied-section", document, &["prologue=./absent.md"], "transclude/missing-file");
    assert_facts(&section, &[("supplier", "setter"), ("setter_argument", "prologue=./absent.md"), ("reference", "./absent.md")]);
    assert!(shown.contains("The reference came from the setter `prologue=./absent.md`, not from the document."), "{shown}");
    let (written, _) = refused("typed-authored-section", "---\nprologue: ./absent.md\n---\nBody.\n", "transclude/missing-file");
    assert!(written["detail"].get("supplier").is_none(), "{written:#}");
    assert_ne!(section["message"], written["message"]);
}

/// Two function failures with different repairs differ in the `fault` token
/// and in the sentence, and neither sends the function's native message.
#[test]
fn a_failed_function_sends_its_fault_token_and_operands() {
    let (zero, shown) = refused("typed-fault-zero", "A {{ 1 / 0 }} b\n", "expression/arguments/invalid-value");
    assert_facts(&zero, &[("reason", "function_error"), ("fault", "division_by_zero"), ("name", "division")]);
    assert!(shown.contains("The expression divides by zero. Guard the divisor."), "{shown}");
    assert!(!shown.contains("Division by zero"), "the native message is not shown: {shown}");

    let (link, shown) = refused("typed-fault-link", "A {{ link(\"https://example.com/x\") }} b\n", "expression/arguments/invalid-value");
    assert_facts(&link, &[("reason", "function_error"), ("fault", "url_needs_label"), ("name", "link")]);
    assert!(shown.contains("`link` with one argument does not accept an HTTP(S) URL. Write `link(target, desc)`."), "{shown}");
    assert_ne!(zero["message"], link["message"]);
}

/// Two shell texts that break different grammar rules differ in the `syntax`
/// token and in the sentence, and neither quotes the shell parser.
#[test]
fn a_malformed_shell_text_sends_the_grammar_rule_it_breaks() {
    let (ternary, shown) = refused("typed-shell-ternary", "---\nv: $(true ? echo a)\n---\nBody.\n", "shell/malformed");
    assert_facts(&ternary, &[("reason", "parse_directive"), ("syntax", "ternary_missing_colon"), ("property", "v")]);
    assert!(shown.contains("The ternary has a `?` and no `:` after it."), "{shown}");

    let (suffix, shown) = refused("typed-shell-suffix", "---\nv: $(echo hi)::bogus\n---\nBody.\n", "shell/malformed");
    assert_facts(&suffix, &[("syntax", "invalid_suffix"), ("suffix_failure", "unknown"), ("suffix", "::bogus")]);
    assert!(shown.contains("`::bogus` is not a suffix Darkmatter knows."), "{shown}");

    let (block, shown) = refused("typed-shell-block", "::shell-block\nls | wc\n::end-block\n", "shell/malformed");
    assert_facts(&block, &[("reason", "shell_block_parse"), ("syntax", "pipe")]);
    assert!(shown.contains("Pipes (`|`) are not allowed."), "{shown}");
    assert!(ternary["message"] != suffix["message"] && suffix["message"] != block["message"]);
}

/// Two document arguments the resolver refuses for different reasons differ
/// in facts and in the sentence, and neither entry repeats the resolver's
/// own message as a display row.
#[test]
fn a_refused_document_argument_sends_the_resolver_rule_and_its_variable() {
    let fixture = CliProcessFixture::named("typed-argument");
    let run = |argument: &str| {
        let data = fixture.command().args(["compose", argument, "--output", "json"]).env_remove("DM_TYPED_ARGUMENT_UNSET").output().expect("md runs");
        let value: Value = serde_json::from_slice(&data.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&data.stdout)));
        let record = value["diagnostics"].as_array().expect("diagnostics").iter().find(|record| record["code"] == "parameters/malformed-path")
            .unwrap_or_else(|| panic!("no parameters/malformed-path record: {value:#}")).clone();
        let human = fixture.command().args(["compose", argument]).env("NO_COLOR", "1").env_remove("DM_TYPED_ARGUMENT_UNSET").output().expect("md runs");
        (record, crate::common::unwrapped(&String::from_utf8_lossy(&human.stderr)))
    };
    let (unset, shown) = run("{{DM_TYPED_ARGUMENT_UNSET}}/doc.md");
    assert_facts(&unset, &[("reason", "document_argument"), ("resolver", "missing_environment_variable"), ("variable", "DM_TYPED_ARGUMENT_UNSET")]);
    assert!(shown.contains("reads the environment variable `DM_TYPED_ARGUMENT_UNSET`, which is not set"), "{shown}");
    assert!(!shown.contains("environment variable `DM_TYPED_ARGUMENT_UNSET` is not set"), "the resolver's sentence is not shown: {shown}");

    let (invalid, shown) = run("@");
    assert!(invalid["detail"].get("resolver").is_none() && invalid["detail"].get("variable").is_none(), "{invalid:#}");
    assert!(shown.contains("failure: "), "the class stays a fact row: {shown}");
    assert_ne!(unset["message"], invalid["message"]);
}

/// A document that cannot be written sends the cause of the `write` failure
/// as a token with the operating system's words beside it, which the
/// document's own `finalize` reads; its native message is never shown.
#[test]
fn an_unwritten_document_sends_the_action_fault_to_the_documents_handler() {
    let fixture = CliProcessFixture::named("typed-action-fault");
    let doc = fixture.write_file(
        "cwd/doc.md",
        &format!(
            "---\nfinalize:\n  - info: \"saw {{{{ err.code }}}} {{{{ err.detail.action }}}} {{{{ err.detail.action_failure }}}} \
             os={{{{ err.detail.os_error != '' }}}} described={{{{ err.detail.description }}}}.\"\n---\n{}\n",
            "document line\n".repeat(64)
        ),
    );
    let mut child = fixture.command_builder().build_std().arg("compose").arg(&doc).env("NO_COLOR", "1")
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .spawn().expect("md starts");
    drop(child.stdout.take());
    let output = child.wait_with_output().expect("md ends");
    let shown = crate::common::unwrapped(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{shown}");
    assert!(shown.contains("saw lifecycle/failed write output_write os=true described=."), "{shown}");
    assert!(shown.contains("The composed document could not be written to standard output. The operating system reported:"), "{shown}");
    assert!(!shown.contains("failed to write the composed document"), "the native message is not shown: {shown}");
}

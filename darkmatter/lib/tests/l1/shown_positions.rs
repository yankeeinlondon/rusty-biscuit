//! F2/L1: a person's log entry never prints the line, column, or offset a
//! parser wrote, while the event's own message and facts keep it.

use biscuit_terminal::components::renderable::TerminalRenderable;
use chrono::Utc;
use darkmatter::findings::{Diagnostic, DiagnosticEntry, Severity};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::presentation::LogEntry;
use darkmatter::user_events::{EventDisposition, EventFacts, EventOrigin, EventSeverity};
use renderable::browser::BrowserRenderable;
use renderable::{OutputOptions, TerminalProfile, Width};
use serde_json::{Value, json};

fn occurrence(code: &str, detail: Value) -> EventOccurrence {
    let mut facts = EventFacts::new(code.parse().unwrap(), detail, EventSeverity::Error, Utc::now()).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    EventOccurrence::new(facts).unwrap()
}

fn coordinate(text: &str) -> Option<&str> {
    ["line ", "column ", "(char ", "(byte ", "offset ", "position ", "index "].into_iter().find_map(|word| {
        text.match_indices(word).map(|(at, _)| &text[at..]).find(|rest| rest[word.len()..].starts_with(|ch: char| ch.is_ascii_digit()))
    })
}

/// Every target a person reads shows `explanation` and no coordinate; the
/// event keeps `written` in its facts, and its message still has the numbers.
fn assert_shown(code: &str, detail: Value, written: &str, explanation: &str) {
    let occurrence = occurrence(code, detail);
    let event = occurrence.finished();
    assert!(coordinate(event.message()).is_some(), "the data message keeps its numbers: {}", event.message());
    assert!(serde_json::to_string(&*event).unwrap().contains(&serde_json::to_string(written).unwrap()), "{event:?}");

    let entry = LogEntry::new(&occurrence, None);
    let terminal = entry.render(&biscuit_terminal::terminal::Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain())));
    for text in [entry.plain(), terminal] {
        assert!(text.contains(explanation), "{explanation}\n{text}");
        assert_eq!(coordinate(&text), None, "{text}");
    }
    assert_eq!(coordinate(&entry.render_html_fragment().render()), None);
}

macro_rules! parser_messages {
    ($($name:ident: $code:literal, $detail:tt, $key:literal = $written:expr => $explanation:expr;)*) => {$(
        #[test]
        fn $name() {
            let mut detail = json!($detail);
            detail[$key] = $written.into();
            assert_shown($code, detail, $written, $explanation);
        }
    )*};
}

const JSON5: &str = "ParsingError: Expecting ']' at end of array: line 1 column 15 (char 14)";
const JSON5_SHOWN: &str = "ParsingError: Expecting ']' at end of array`";
const JSON: &str = "EOF while parsing a list at line 1 column 15";
const JSON_SHOWN: &str = "`EOF while parsing a list`";
const YAML: &str = "did not find expected ',' or ']' at line 3 column 1, while parsing a flow sequence at line 2 column 8";
const YAML_SHOWN: &str = "`did not find expected ',' or ']', while parsing a flow sequence`";

parser_messages! {
    frontmatter_yaml: "frontmatter/malformed", {"reason": "yaml_syntax"}, "parser_message" = YAML => YAML_SHOWN;
    source_yaml: "frontmatter/malformed", {"reason": "source_yaml_syntax"}, "parser_message" = YAML => YAML_SHOWN;
    source_json5: "frontmatter/malformed", {"reason": "json5_syntax"}, "parser_message" = JSON5 => JSON5_SHOWN;
    source_json_line: "frontmatter/malformed", {"reason": "json_line_syntax"}, "parser_message" = "line 2: EOF while parsing a list at line 1 column 15" => JSON_SHOWN;
    repeated_key: "frontmatter/malformed", {"reason": "yaml_syntax"}, "parser_message" = "duplicate entry with key \"a\"; the key is first written at line 1 column 1"
        => "`duplicate entry with key \"a\"`";
    data_yaml: "data/malformed", {"reason": "syntax", "file": "d.yaml", "format": "yaml"}, "parser_error" = YAML => YAML_SHOWN;
    data_json: "data/malformed", {"reason": "syntax", "file": "d.json", "format": "json"}, "parser_error" = JSON => JSON_SHOWN;
    data_json5: "data/malformed", {"reason": "syntax", "file": "d.json5", "format": "json5"}, "parser_error" = JSON5 => JSON5_SHOWN;
    data_json_lines: "data/malformed", {"reason": "syntax", "file": "d.jsonl", "format": "jsonl"}, "parser_error" = "line 1: EOF while parsing a list" => JSON_SHOWN;
    data_csv: "data/malformed", {"reason": "syntax", "file": "d.csv", "format": "csv"}, "parser_error" = "row on line 2 (byte 4) has 3 fields; the header has 2"
        => "`row has 3 fields; the header has 2`";
    data_toml: "data/malformed", {"reason": "syntax", "file": "d.toml", "format": "toml"},
        "parser_error" = "TOML parse error at line 3, column 1\n  |\n3 | b=2\n  | ^\nmissing comma between array elements, expected `,`\n"
        => "missing comma between array elements, expected";
    schema_document: "schema/malformed", {"reason": "schema_document"}, "parser_message" = JSON => JSON_SHOWN;
    schema_baseline: "schema/malformed", {"reason": "baseline_yaml"}, "parser_message" = YAML => YAML_SHOWN;
    schema_trigger: "schema/malformed", {"reason": "trigger_envelope_yaml"}, "parser_message" = YAML => YAML_SHOWN;
    configuration_yaml: "config/malformed", {"reason": "yaml_syntax", "revision": "user"}, "parser_message" = YAML => YAML_SHOWN;
    configuration_target: "config/malformed", {"reason": "target_yaml_syntax", "reference": "./p.yaml", "target": "/r/p.yaml"}, "parser_message" = YAML => YAML_SHOWN;
    configuration_json: "config/malformed", {"reason": "json_parse"}, "parser_message" = JSON => JSON_SHOWN;
    command_json5: "command/malformed", {"reason": "set_malformed", "option": "--set"}, "parser_message" = JSON5 => JSON5_SHOWN;
    agent_frontmatter: "output/invalid-value", {"reason": "agent_frontmatter_rejected", "cause": "invalid_yaml"}, "parser_message" = YAML => YAML_SHOWN;
    stored_hash: "parameters/invalid-value", {"reason": "malformed_stored_hash", "hash_failure": "detailed_shape", "property": "hash"}, "parser_message" = JSON => JSON_SHOWN;
    markdown_tree: "directive/malformed", {"reason": "ast_parse"}, "parser_message" = "expected a closing tag at line 4 column 2" => "`expected a closing tag`";
    glob_compiler: "directive/invalid-option", {"reason": "invalid_glob", "directive": "file-links", "value": "a[1"}, "parser_message" = "unclosed character class at position 1"
        => "`unclosed character class`";
    ignore_rules: "directive/invalid-option", {"reason": "ignore_rules", "directive": "file-links"}, "parser_message" = "/r/.gitignore: line 3: error parsing glob"
        => "`/r/.gitignore: error parsing glob`";
    typed_settings: "config/invalid-value", {"reason": "schema_violation", "rule": "typed_read"}, "parser_message" = "invalid type: null, expected a map at line 2 column 3"
        => "`invalid type: null, expected a map`";
    host_manifest: "integration/malformed", {"reason": "manifest_yaml_syntax"}, "parser_message" = YAML => YAML_SHOWN;
    inclusion_setter: "transclude/invalid-option", {"reason": "assignment_not_json5", "option": "set"}, "parser_message" = JSON5 => "ParsingError: Expecting ']' at end of array";
    style_highlighter: "style/invalid-value", {"reason": "highlight_failed"}, "parser_message" = "unknown token at line 2 column 3" => "`unknown token`";
}

/// The offset is a fact of its own here, not part of a parser's message.
#[test]
fn invalid_utf8_data_shows_no_offset() {
    let detail = json!({"reason": "not_utf8", "file": "d.yaml", "format": "yaml", "data_location": {"file": "d.yaml", "byte_offset": 3}});
    let occurrence = occurrence("data/malformed", detail);
    assert!(occurrence.finished().message().contains("offset 3"));
    let shown = LogEntry::new(&occurrence, None).plain();
    assert!(shown.contains("but the file is not UTF-8 text"), "{shown}");
    assert_eq!(coordinate(&shown), None, "{shown}");
}

#[test]
fn a_property_in_the_body_is_named_without_its_line() {
    let detail = json!({"reason": "removed_grammar", "rule": "renamed", "name": "iteration", "replacement": "loop.count", "property": "body:12"});
    let occurrence = occurrence("lifecycle/removed", detail);
    assert!(occurrence.finished().message().contains("body:12"), "{}", occurrence.finished().message());
    let shown = LogEntry::new(&occurrence, None).plain();
    assert!(shown.contains("`body`") && !shown.contains("body:"), "{shown}");
}

/// Only a parser's own words are changed: a value the author wrote that reads
/// like a coordinate stays, whether a fact holds it or the parser quotes it.
#[test]
fn authored_text_that_reads_like_a_position_is_kept() {
    let detail = json!({"reason": "duplicate_key", "key": "at line 3 column 4", "property": "style", "value": "style={ at line 3 column 4 }"});
    let shown = LogEntry::new(&occurrence("command/malformed", detail), None).plain();
    assert!(shown.contains("writes the key `at line 3 column 4` twice"), "{shown}");

    let detail = json!({"reason": "yaml_syntax", "parser_message": "duplicate entry with key \"x at line 1 column 2\" at line 3 column 4"});
    let shown = LogEntry::new(&occurrence("frontmatter/malformed", detail), None).plain();
    assert!(shown.contains("`duplicate entry with key \"x at line 1 column 2\"`"), "{shown}");
}

/// A record with no event draws its own message, unless its producer gave a
/// person's form of it; the record keeps the numbers either way.
#[test]
fn an_unclassified_record_draws_the_form_its_producer_gave() {
    let mut record = Diagnostic::projected("config.provider_default_unreadable", Severity::Info, "skipped it (line 2, column 3)", None);
    record.display.message = Some("skipped it".into());
    let terminal = biscuit_terminal::terminal::Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain()));
    let shown = DiagnosticEntry::new(&record, None).render(&terminal);
    assert!(shown.contains("skipped it") && coordinate(&shown).is_none(), "{shown}");
    assert_eq!(serde_json::to_value(&record).unwrap()["message"], "skipped it (line 2, column 3)");
}

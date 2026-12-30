# Classified user-event records

Library consumers can use `darkmatter::user_events` to describe a problem
with a typed classification and serialize its facts independently of its
presentation. The CLI, lifecycle `err` values, and DMLS expose this classified record.
Routine notices keep their existing command-specific shape.

## Start here

A **user event** is an error or warning with a registered code such as
`schema/unknown`. Two parties make one:

- the **producer**, the Rust code that detects the problem, supplies typed
  facts (a name, a count, a reason token) and, when it holds it, the authored
  source the problem sits in;
- the code's **template**, a Markdown file at
  `darkmatter/user-events/<code>/event.md`, writes every word a person reads:
  the title, the explanation, and the remedy.

Rewording a message therefore means editing Markdown, never Rust.

| You want to | Read |
| --- | --- |
| reword a message, or add a hint for one tool | [Write the body](#write-the-body) |
| add, rename, or remove a fact | [Account for every declared fact](#account-for-every-declared-fact) |
| show the authored lines a problem sits in | [Write the body](#write-the-body), "The source excerpt" |
| handle an error from a document | [Use the record in a lifecycle](#use-the-record-in-a-lifecycle) |
| know what a program receives and what a person sees | [What each reader receives](#what-each-reader-receives) |
| raise an event from Rust | [Capture and finish a record](#capture-and-finish-a-record) |

### From capture to each reader

```mermaid
flowchart LR
    F[Producer: typed facts] --> T
    S[Producer: captured authored source] --> H
    T[Passive preparation:<br/>select the template, verify it,<br/>account for every declared fact] --> M[Prose record:<br/>title and message]
    T --> P[Presentation plan:<br/>prose and excerpt placements]
    M --> J[JSON record]
    M --> L[Lifecycle err]
    P --> H[Human entry]
    H --> X[Terminal]
    H --> Y[HTML]
    H --> Z[Editor hover:<br/>Markdown or plain]
```

**Passive** means the template is parsed and checked, and its expressions are
evaluated against the facts, without reading a file, the network, the
environment, or the clock, and without composing the template as a document.
The prose record is what programs and lifecycle handlers receive. The
presentation plan adds the places where the template asked for a source
excerpt; only the human views fill them, from source the producer captured.

## Select a classification

A classification names the construct and problem, with an optional narrower
kind. Exact parsing accepts only raisable codes. For example,
`agent/plan-capped` is raisable without a known window, while
`agent/plan-capped/weekly` identifies the window. A grouping node such as
`expression/arguments` can match descendants but cannot be raised itself.

```rust
use darkmatter::user_events::{Classification, ClassificationPrefix};

let code: Classification = "agent/plan-capped/weekly".parse()?;
let prefix: ClassificationPrefix = "agent/plan-capped".parse()?;
assert!(prefix.matches(code));
assert_eq!(code.type_segment(), "agent");
assert_eq!(code.subtype(), "plan-capped");
assert_eq!(code.kind(), Some("weekly"));
```

Prefix matching compares complete slash-separated segments. Parsing is exact:
leading or trailing slashes, different case, whitespace, and unknown nodes
are errors. `Classification::all()`, `Classification::types()`, and
`ClassificationPrefix::all()` return bytewise sorted inventories. Registration
does not imply that a command already produces the code.

`Classification::as_schema()` generates the committed classification partial
used by the shipped schema resolver. Its five named types, `code`, `type`,
`subtype`, `kind`, and `prefix`, describe the codes a producer can report
today, each of their segments, and every matchable node. A planned code, such
as `condition/always-true`, is only a `prefix` node until a producer reports
it: a property typed `user_event@darkmatter:user-event` neither accepts nor
completes it.

## Capture and finish a record

Capture an observation time and the producer's known severity with the typed
detail object. Keep that observation when the same occurrence reaches several
consumers. A finished event adds the prepared title and Markdown message.

```rust
use chrono::Utc;
use darkmatter::user_events::{
    EventDisposition, EventFacts, EventOrigin, EventSeverity, UserEvent,
};
use serde::Serialize;

#[derive(Serialize)]
struct Undefined { name: String }

let mut facts = EventFacts::new(
    "interpolate/undefined-untyped".parse()?,
    Undefined { name: "nmae".into() },
    EventSeverity::Warn,
    Utc::now(),
)?;
facts.origin = Some(EventOrigin::Author);
facts.disposition = Some(EventDisposition::Correctable);
let event = UserEvent::new(facts, None, "Unknown property", "`nmae` is undefined.")?;
let data = serde_json::to_value(event)?;
```

Detail must serialize to an object. The embedded catalog validates template-specific
detail and prepares messages through `EventOccurrence`; callers can also supply
finished text directly with `UserEvent::new`.
Titles must be nonempty single-line text without control characters.

A producer's explicit severity override wins over a template default. Without
either, the record retains the producer's severity. Passing `None` as the
template severity preserves that fallback when preparation fails. Whether a
policy stops execution is independent of severity: a warning remains `warn`
even when a caller makes it blocking.

Errors and warnings require both `origin` and `disposition`. Info and debug
may omit both for routine messages; supplying only one is invalid. Optional
values are omitted from serialized records, while `trail`, `related`, and
`detail` are always present. `code`, `type`, `subtype`, and optional `kind`
are derived from the classification so they cannot drift apart.

Every record, its cause, and the lifecycle `err` value also carry `app`, the
tool reporting the event: `md`, `claudine`, or `dmls`. `EventFacts::new`
starts at `md`; Claudine attributes every event it delivers to `claudine`,
including one a Darkmatter check produced, and its cause with it; the
language server attributes the events it publishes to `dmls`. The tool
that reports the event decides `app`, not the host a document is written for:
`md compose` on a Claudine prompt still reports `md`. A template or handler
reads it as `err.app`, for example to name the right command in a remedy.

## Preserve evidence and retry timing

Use `EventLocation` for a proven file and optional one-based line and column;
positions use `NonZeroUsize`. Caller-supplied values without an authored
position should not borrow the displaced document's line. `EventTrailFrame`
keeps outer-to-inner `included`, `iteration`, `task`, `group`, and `sequence`
frames. Iterations retain their original zero-based index or mapping key and
collection; host frames retain their property path. `EventRelated` pairs a
location with a note. Excerpts, byte spans, and internal identity stay outside
the serialized record. Reference events (`transclude/*`, `link/*`,
`image/*`) carry the resolver's evidence as facts of their own: the reference
as written in `detail.reference`, the construct that wrote it in
`detail.construct`, the failure class in `detail.failure`, and, when the
resolver established them, `detail.base`, `detail.resolved`,
`detail.searched`, and `detail.suggestions`. There is no nested
`reference_details` object. These facts are available in machine reports as
well as human entries.

`detail` holds facts, never sentences. A producer supplies a name, a count, a
type, or a reason token such as `action_placement`; the code's template turns
them into the explanation and the remedy. Text quoted
from outside, such as an operating-system error or a provider's message, is a
fact too, under a name that says what it is. No shipped template declares a
producer-written `hint`, `notes`, `explanation`, or prose `reason`, so do not
add one or build a handler on one.

The document and configuration families show the rule: `lifecycle/not-allowed`,
`parameters/*`, `schema/*`, `list/*`, `frontmatter/malformed`, `config/*`, and
`integration/*`. On them `detail.reason` is always a snake_case token that
names what went wrong, the template's `detail` declaration lists every token
it accepts, and the only free text is outside text quoted under
`parser_message`, `validator_message`, or `os_error`. A handler matches the
token:

```yaml
failure:
    - when: "err.code == 'parameters/unknown' && err.detail.reason == 'near_miss_key'"
      warn: "Did you mean {{ err.detail.suggestions[0] }}?"
    - when: "err.code == 'frontmatter/malformed' && err.detail.reason == 'yaml_syntax'"
      warn: "The YAML parser reported: {{ err.detail.parser_message }}"
    - when: "err.code == 'integration/missing-file' && err.detail.reason == 'manifest_missing'"
      warn: "Host registration {{ err.detail.reference }} names no manifest file."
```

#### When one reason has several repairs

Some reasons cover causes that are corrected in different ways. A glob can be
refused for its syntax or for a prefix it may not carry; a setting can have the
wrong type or a value below its minimum. On those records a second fact names
the rule that was broken, and each operand of that rule is its own fact, so a
handler never needs the message to choose a repair:

| Code and `detail.reason` | Fact that tells the causes apart | Operands |
| --- | --- | --- |
| `config/invalid-value`, `invalid_glob` | `failure`: `syntax`, `recursive_prefix`, `remote_prefix`, `malformed_prefix` | `value`; `glob_error` (the glob parser's words) for `syntax` |
| `config/invalid-value`, `expansion_failed` | `name`: the environment variable that is not set, absent when the pattern failed for another cause | `value` |
| `shell/allowlist/malformed`, `invalid_shell_rule` | `failure`: `unknown_form`, `template_shape` | `value`; for `template_shape`, `shape_failure` (`grammar`, `invalid_escape`, `unquoted_character`, `unescaped_brace`, `unterminated_placeholder`, `invalid_type`, `constraint`, `annotation`, `named_type`, `unsupported_type`, `unknown`) with `grammar` (the command-grammar rule), `character`, or `placeholder_type` |
| `config/malformed-path`, `committed_tree_unreadable` | `git_error`: Git's own message | |
| `config/malformed-path`, `target_links_refused` | `link_failure`: `cycle`, `too_many`, `not_utf8` | `link`, the symbolic link that cannot be followed |
| `integration/malformed` and `integration/conflict`, `functions_incomplete` | `functions[].cause`: `artifact_absent`, `artifact_unreadable`, `artifact_malformed`, `unknown_format_version`, `stale_catalog`, `missing_entry`, `invalid_entry`, `name_conflict` | `functions[].name`, and `functions[].pointer` into the facts file when the cause is one entry |
| `integration/malformed`, `catalog_invalid`, `library_invalid`, `namespace_invalid` | `cause`: the schema reason behind the refusal, such as `grammar` or `callable_catalog`; `namespace_invalid` also sends `failure` (`envelope`, `unresolved_schema`, `not_one_object`) | `parser_message` when the JSON or YAML parser reported it; for a type string that does not parse, `grammar` (the rule) with its operands (`construct`, `option`, `type_name`, `grammar_name`, `grammar_other`, `expected[]`, `found`, `count`, `limit`, `actual_type`, `position`); for a callable catalog, `catalog` (the rule), `callable`, `callable_other` |
| `schema/malformed`, `grammar` | `grammar`: the rule the type string breaks, such as `unknown_option`, `unclosed`, `unexpected`, `not_allowed`, `duplicate`, `wrong_shape` | `property`, and per rule `construct`, `inner`, `type_name`, `option`, `other`, `expected[]`, `found`, `limit`, `position` |
| `schema/invalid-type`, `callable_catalog` | `catalog`: the catalog rule, such as `missing_categories`, `duplicate_category`, `built_in_name`, `differing_categories`, `duplicate_overload` | `callable`, `callable_other`; the `grammar` facts when a callable's type string does not parse |
| `style/invalid-value`, `invalid_length`, `invalid_color`, `invalid_rule` | `rule`: `unsupported_unit`, `negative`, `malformed_percent`, `percent_range`, `zero_width`, …; `hex_length`, `non_hex_digit`, `opacity_range`, `unrecognized`, …; `rules_not_mapping`, `unknown_rule`, `rule_value` | `property`, `value`, and `allowed[]` where the field accepts a fixed set |
| `frontmatter/malformed` and `config/malformed`, `yaml_syntax` (also `source_yaml_syntax`, `target_yaml_syntax`) | `parser_message` when the YAML parser refused the text; otherwise `rule`: `number_inexact`, `number_not_finite`, `number_underflow`, `non_string_key`, and in an editor `nesting_depth`, `anchor_count`, `alias_expansion`, `circular_alias`, `undefined_alias`, `unresolved_scalar`, `unexpected_end`, `unreadable` | `number` (as written) for the number rules; `alias` for the alias rules |
| `parameters/*` schema problems | `via`: who supplied the value (`frontmatter`, `setter`, `with`, `directive_set`, `lifecycle_set`, `lifecycle_action`, `parent`, `state`, `default`, `data`, `caller`, `schema-default`, or `file` for a `--style` file) | `property`; `setter_argument` (the `key=value` as written) for a command-line setter; `supplier_action` and `supplier_key` for a lifecycle action's `with`, `supplier_key` for a task's `with`, `supplier_event` for a lifecycle `set`; `validator_message` holds the validator's words only, never the supplier |
| `parameters/invalid-value`, `config/invalid-value`, `config/malformed-path`, `integration/malformed`, `list/invalid-value`, each `output/invalid-value` problem, and `schema/malformed` (`invalid_default`; each item of `refusals` when a default is refused more than once), a SimplifiedSchema keyword's refusal | `keyword.rule`: `integer_magnitude`, `url_scheme`, `match_arm`, `datetime_format`, `time_format`, `declaration_form`, `declaration_not_required`, `declaration_not_container`, `declaration_not_mapping`, `declaration_missing_property`, `declaration_unparsed`, `error_record`; or `keyword.grammar` (the schema grammar's rule) when a value that must be a declaration does not parse | under `keyword`: `allowed[]` (URL schemes, or `match(...)` groups), `expected[]` (the admitted forms), `found`, `name` and `arm` (the declared property and root-union alternative judged), `actual_type`; for `grammar`, that rule's operands |
| `schema/malformed`, `trigger_match` | `rule`: `unknown_keys`, `missing_key`, `wrong_shape`, `null_value`, `empty`, `non_string_key`, `invalid_name`, `count_out_of_range`, `path_pattern`, `type_expression`, `union_not_allowed`, `duplicate_name` | `field`, and per rule `keys[]` and `allowed[]`, `missing_key`, `expected_type` and `actual_type`, `value`, `count` and `children`, `failure` and `glob_error`, the `grammar` rule and its operands for `type_expression`, `others[]` |
| `data/invalid-type`, `contract_mismatch` | `violation`: `wrong_type`, `malformed_text`, `number_not_admitted`, `constraint`, `missing_required`, `unexpected_element`, `unexpected_property`, `ambiguous_union`, `conflicting_declarations`, `no_option_accepts`, `assertion_failed`, `resource_limit` | `constraint` (the rule as the contract wrote it) for `constraint`; `expected_type`, `actual_type`, `data_location` |

```yaml
failure:
    - when: "err.code == 'config/invalid-value' && err.detail.reason == 'invalid_glob' && err.detail.failure == 'recursive_prefix'"
      warn: "Remove the `**/` prefix from {{ err.detail.value }}; a permission pattern may not start with it."
    - when: "err.code == 'integration/malformed' && err.detail.reason == 'functions_incomplete'"
      warn: "{{ err.detail.functions[0].name }} is unusable: {{ err.detail.functions[0].cause }}"
```

The expression families follow the same rule: `expression/*` (including
`expression/arguments/*`), `interpolate/not-allowed`,
`interpolate/undefined-untyped`, `condition/undefined-untyped`, and
`collection/*`. Except on the two `undefined-untyped` codes, which describe
one kind of read and carry no reason, `detail.reason`
names the kind of failure (`unknown_function`, `arity`, `parse`,
`context_not_captured`, `untyped_source`, …) and the operands are typed:

| Fact | Meaning |
| --- | --- |
| `name` | the function, operator, variable, or path as written |
| `suggestion` | the nearest known name, present only when one is close |
| `signatures` | every signature of the called function |
| `argument_count`, `minimum`, `maximum` | arguments supplied and the accepted bounds; `maximum` is absent when a signature takes any number |
| `arguments[]` | per argument: `parameter`, 1-based `position`, `expected_type`, `actual_type` |
| `expression`, `property`, `via`, `list` | where the expression was written; `list` holds the list `key`, `row`, and `id` of a list template |
| `limit`, `used`, `requested`, `limit_kind` | the counters of an exhausted collection allowance |

A syntax or callback refusal sends tokens too, never the parser's sentence:

| Code and reason | Token | Operands |
| --- | --- | --- |
| `expression/malformed`, `parse` or `condition_parse` | `syntax`: what the parser met, such as `unexpected_end`, `unexpected_token`, `unterminated_string` | `expected` (what it still needed), `found` (the text it met) |
| `expression/malformed`, an invalid `::map` or `::filter` callback | `failure`: which callback rule is broken | `binding`, `protected`, `field`, `entry_type` |
| `collection/not-iterable` | | `actual_type`, `declared` |
| `collection/invalid-type` | `failure`: `not_an_object`, `missing_field` | `role`, `field`, `entry_type` |
| `expression/arguments/invalid-value`, a lifecycle action's arguments | `rule` | `subject`, `parameters`, `value`, `actual_type`, `count`, `minimum`, `maximum`, `accepted` |
| `expression/arguments/invalid-value`, a function that refuses a value or whose work fails | `fault`: `division_by_zero`, `remainder_by_zero`, `overflow`, `not_numeric`, `not_finite`, `out_of_range`, `wrong_type`, `empty_value`, `unknown_option`, `unsupported_combination`, `invalid_identifier`, `invalid_query`, `invalid_date`, `invalid_duration`, `invalid_address`, `invalid_url`, `url_needs_label`, `remote_url`, `not_portable`, `invalid_skill_name`, `no_remote`, `markdown_parse`, `schema_unusable`, `scan_failed`, `probe_failed`, `git_failed`, `template_failed`, `nested_failed`, `pure_only`, `effect_in_list_template`, `compose_only`, `context_required`, `host_runtime_required`, `host_failed`, `internal_defect` | `name`, and per fault `parameter`, `value`, `minimum`, `maximum`, `expected_type`, `actual_type`, `allowed[]`, `conflicts_with`, `identifier_form`, `duration_fault`, `unit`, `stage`, `probe`, `target`, `scope`, `path`, `reference`, `repository`, `branch`, `defect`, `position`; quoted from outside Darkmatter: `os_error`, `git_error`, `parser_message`, `provider_error`, `host_error` |

```yaml
failure:
    - when: "err.code == 'expression/malformed' && err.detail.syntax == 'unexpected_end'"
      warn: "{{ err.detail.expression }} is unfinished"
```

The only free text is quoted from outside Darkmatter: `os_error`, and on
`expression/arguments/invalid-value` the fields named for their source in
the row above. A function's own refusal is `fault` and its operands, and a
lifecycle action's argument refusal is `rule` and its operands:

```yaml
failure:
    - when: "err.code == 'expression/arguments/invalid-value' && err.detail.fault == 'division_by_zero'"
      warn: "{{ err.detail.expression }} divides by zero"
```

An unknown function shows different remedies
per app: under `md` it explains that host-added functions exist only when that
host composes the document; under `claudine` it points to reinstalling the
host registration.

```yaml
failure:
    - when: "err.code == 'expression/unknown' && err.detail.reason == 'unknown_function'"
      warn: "{{ err.detail.name }} is not a function{{ err.detail.suggestion ? '; try ' + err.detail.suggestion : '' }}"
    - when: "err.code == 'expression/arguments/missing'"
      warn: "{{ err.detail.name }} needs at least {{ err.detail.minimum }} arguments"
```

The document families follow it too: `data/*`, `directive/*`,
`code-block/unknown`, `heading/*`, `style/*`, and `body/empty`. Their
`detail.reason` names the variant (`header_names`, `unterminated_block`,
`skipped_level`, `deprecated_key`, `excluded_blocks`, …) and the operands are
typed: the directive, option, and value as written, heading levels, the style
key and its replacement, or the conditions that left every block out. A
directive Darkmatter's own parser refuses (`directive/malformed`) sends
`failure` (`missing_target`, `unexpected_text`, `repeated_option`, …) with
`option`, `other_option`, `expected`, and `found`; a skipped directive sends
`absent_target` or `no_matches` on `transclude/missing`, and an option a
directive does not take sends `unknown_option` on `directive/invalid-option`.
The only free text is a third-party parser's or validator's own words, quoted under
`parser_error`, `parser_message`, or `validator_message`. The tokens of
`data/*` are listed in [Loading Data](../topics/loading-data.md#handling-a-data-failure),
those of `style/*` in [Style input errors](../cli/data-contracts.md#style-input-errors),
and those of `body/empty` in
[Finding codes for checks that keep going](../cli/data-contracts.md#finding-codes-for-checks-that-keep-going).

```yaml
failure:
    - when: "err.code == 'directive/unclosed' && err.detail.reason == 'unterminated_block'"
      warn: "Close {{ err.detail.opening }} with ::end-block."
    - when: "err.code == 'body/empty' && err.detail.reason == 'excluded_blocks'"
      warn: "Every block was left out; {{ err.detail.blocks[0].condition }} was false."
```

A namespace file (`kind: namespace-schema`) that lists `categories:` is
checked against its members' `category(...)` annotations, including those in
a library it imports, both when a host registers it and when
`md schema validate` checks it. Names compare exactly, so `category(pass)`
does not match a listed `Pass`. Each refusal is a `schema/*` code with its own
reason token, and `detail.property` is the annotation's or entry's authored
path in the file that wrote it, such as `types.context.branch`:

| Problem | Code | `detail.reason` | Operands |
| --- | --- | --- | --- |
| a `category(...)` the list does not declare | `schema/unknown` | `undeclared_category` | `category`, `property`, `namespace_file` (the file whose list was checked) |
| an entry that repeats an earlier one | `schema/conflict` | `duplicate_category` | `name`, `property` |
| an entry with a blank name, or a blank description after `->` | `schema/malformed` | `blank_category_name`, `blank_category_description` | `property` |

An undeclared category is located at the annotation, in the file that wrote
it, with the namespace's `categories:` list as its related location; a
repeated entry's related location is the first entry. The repair is either
place: add the name to the list, or change the annotation to a listed name.
See [Namespace categories](../cli/schema.md#namespace-categories) for the
command-line output.

```yaml
failure:
    - when: "err.code == 'schema/unknown' && err.detail.reason == 'undeclared_category'"
      warn: "{{ err.detail.property }} uses category({{ err.detail.category }}); list it in {{ err.detail.namespace_file }} or use a listed name."
    - when: "err.code == 'schema/conflict' && err.detail.reason == 'duplicate_category'"
      warn: "The category {{ err.detail.name }} is listed twice."
```

`UserEventCause::from(event)` retains the immediate cause's own classification,
facts, and finished text. Its shape cannot contain another cause. Set
`UserEvent::cause` to that value when an underlying classified failure is known.

Observation and retry times are `DateTime<Utc>` and serialize as RFC 3339 UTC
with a `Z` suffix and fractional precision when needed. The helper
`calculate_retry_at(at, reset, delay_ms)` takes the later usable bound from an
absolute reset string and a nonnegative delay relative to observation. It
ignores malformed resets and negative or overflowing delays; with neither
usable input it returns `None`. Execution policy still controls wait limits
and safety margins.

The shipped named-type partials are available through the ordinary schema
resolver as `code@darkmatter:classification`,
`event_facts@darkmatter:user-event`, `user_event_cause@darkmatter:user-event`,
and `user_event@darkmatter:user-event`.

### Which producers keep the source

A message can show the authored lines only when the code that found the
problem kept them (see [The source excerpt](#write-the-body)). The rule is: a
producer that reports a line, and holds the text that line is in, keeps the
site. One test per crate checks that rule, so it is not a matter of opinion
which producers must do so.

The test reads the crate's production source and finds every place that
builds a position with a line (a "located diagnostic"). Each place must be
accounted for in a table beside the test, in one of two ways:

| Entry | Meaning |
| --- | --- |
| `Captures` or `CapturedBy` | the site is kept, here or by the named function that attaches it |
| `NoSite` | a named exception: no site is kept, for the one reason the entry gives |

A place on the exception list is accepted behavior, not a defect: its entry
shows a location link and no excerpt. Typical reasons are that the value was
supplied by a caller and not written in a document, that the text may have
been rewritten after `initialize`, that the producer is handed a position and
no text, or that the code's template places no `::code`. A `LinkOnly` entry
names an accepted producer that reports a file and no line.

```mermaid
flowchart TD
    N[New code builds a position with a line] --> Q{Does it hold the authored text?}
    Q -- yes --> C[Keep the site, add a Captures entry]
    Q -- no --> X[Add a NoSite entry with the reason]
    C --> T[Guard test passes]
    X --> T
    N -. neither .-> F[Guard test fails and prints both ways out]
```

For example, a producer that reports a line of a trigger file it never loaded
is listed like this:

```rust
Entry::NoSite {
    path: "commands/trigger_findings.rs",
    item: "finding_diagnostic",
    count: 1,
    reason: "the position is in a trigger file, whose text the finding does not carry",
},
```

The tables live in `tests/l1/located_diagnostic_guard.rs` of `darkmatter/lib`,
`darkmatter/cli`, `darkmatter/dmls`, `claudine/lib`, and `claudine/cli`; the
scan they share is `darkmatter/cli/tests/common/located_diagnostic_guard.rs`.
Run one with `just test-slice 'test(/located_diagnostic_guard/)'` from
`darkmatter/` or `claudine/`. The test fails when a new located diagnostic is
in neither column, when an item's count changes, and when an entry no longer
matches the code, and it names the file and line.


## Prepare an embedded message

Templates ship with Darkmatter; they are not loaded from the working directory
at runtime. A short CLI invocation prepares only its selected templates and
ancestors, cached for reuse. Authoring tools and the required catalog verifier
prepare and check the full inventory. `user_events::catalog::EventOccurrence::new(facts)` captures one
occurrence, and `finished()` returns a shared `Arc<UserEvent>`. Cloning the
occurrence preserves its memoized result, observation time, and facts.

When a template cannot be prepared for an occurrence (for example, a producer
sent a fact the template does not declare), the entry falls back to a literal
message with the classification as its title:

```text
■ Warning: interpolate/not-allowed (interpolate/not-allowed)
┃
┃ The message for this event could not be prepared.
```

The fallback keeps the producer's severity, observation time, facts, cause,
and terminal delivery claim, and the operation that raised the event returns
the result it would have returned anyway. Darkmatter never raises a second
event about the template failure. A fallback has no presentation plan, so it
shows no excerpt.

The catalog selects the longest registered template prefix. For example,
`agent/plan-capped/5-hour` selects the `agent/plan-capped` template, while
`agent/plan-capped/weekly` selects its weekly override. Both templates preserve
the same inherited detail types and optional fields.
Active coverage is explicit; registration alone does not require a template for
a code no producer raises yet. Undefined document-property and closed-object member
reads attach occurrences in composition, Claudine, and DMLS. Document checks
also attach typed occurrences for parameters, frontmatter, schema definitions,
expressions, directives, transclusions, collections, data, references, headings,
styles, lists, and code-block languages. Execution and provider verdicts also
carry typed occurrences shared by reports, handlers and display.

See [From capture to each reader](#from-capture-to-each-reader) for the whole
path.

### Read a code's detail fields

A program that offers `err.detail.` completion, or lists what each code
carries, needs a code's field names and types but no message. Ask for those
alone with `embedded_detail`. For example, `agent/plan-capped/5-hour` has no
template of its own, so it answers with its parent's fields:

```rust
use darkmatter::user_events::catalog::embedded_detail;

match embedded_detail("agent/plan-capped/5-hour".parse()?)? {
    Some(detail) => {
        // Where the fields are declared.
        assert_eq!(detail.prefix(), "agent/plan-capped");
        // Their names, in the order the template writes them.
        println!("{}", detail.field_names().join(", "));
        // Their types and constraints, nested fields included.
        let schema = detail.schema();
    }
    None => println!("no shipped template covers this code"),
}
```

The call has three outcomes:

| Result | Meaning |
| --- | --- |
| `Ok(Some(detail))` | the declaration of the template the code selects |
| `Ok(None)` | no shipped template covers the code |
| `Err(error)` | the selected template declares its detail badly; `error` is the same located `TemplateError` that preparing the whole template returns |

`field_names()` leaves out settings such as `$constraints`; `declaration()`
returns the authored mapping with them included.

Choose the reader by what you need, because preparing a message costs far more
than reading its fields:

| You need | Use | What it prepares |
| --- | --- | --- |
| the fields of one code | `embedded_detail(code)` | that template's detail declaration |
| the message of one event | `EventOccurrence::finished()` | the code's template and its ancestors, and its cause's template |
| every template, checked | `embedded_catalog()` | all of them: fields, examples, and messages |

Each shipped template is prepared at most once in a process, and the values
you borrow stay valid until it ends. Reading a code's fields never prepares
its message. Asking for the message later reuses the fields already read.

Text you supply yourself is separate. `DetailDeclaration::parse(prefix, text)`,
`PreparedTemplate::parse(prefix, text)`, and `PreparedCatalog::parse(sources)`
read exactly that text on every call and never change what the process holds
for the shipped templates, so an editor can check an unsaved template without
affecting the messages it shows.

## Read an undefined-value occurrence

After composition, `ComposeWarning::user_event()` and the projected
`Diagnostic::user_event()` return the same `Arc<UserEvent>`. A blocking policy
uses the original warning occurrence, so `--deny all` changes the run outcome
while the event keeps severity `warn`. The lifecycle failure adapter retains
that occurrence too; its `err.*` value is the same finished event.

For `Hello {{ nmae }}`, the event has code
`interpolate/undefined-untyped`, title `Undefined Variable: nmae`, and detail:

```json
{"name":"nmae","site":"interpolation","certain":true,"consequence":"null"}
```

The runtime does not invent a spelling suggestion. A reached condition such
as `::block when="nmae"` uses `condition/undefined-untyped` and
`site: condition`. Its absent read is known to be `null`; the event does not
claim that every expression containing that read evaluates false.

A known-object read such as `server.nmae` records `name: server`,
`member: nmae`, and the proven base's `declared_type`. Its title identifies
the missing member. Reaching a member selector is recorded before its base
finishes evaluating, so this finding omits `consequence` rather than claiming
a returned value it has not observed. Optional or absence-handled reads keep
the existing warning selection rules.

DMLS attaches the same classified shape under diagnostic `data.user_event`.
The published diagnostic uses the event's code. Read
`data.user_event.message` for its prepared Markdown. Protocol ranges,
messages, and fixes keep the editor diagnostic's own representation. Directive
predicates are checked for missing roots as well as missing members and
invalid calls. Repeated publications of one frontmatter analysis snapshot
reuse the same occurrence and observation time. Passive predictions use `certain: false`, omit a recovery consequence, and keep any
spelling suggestion the analyzer proved.

An occurrence retains its original observation time and display evidence
across report clones. Read that evidence through
`warning.event.occurrence().map(|event| event.evidence())`; it includes the
authored source the producer already held and never rereads the file.
Evidence, preparation metadata, warning identity, and deduplication keys
remain outside the event's serialized record. Supplied values with no
provable authored position carry no borrowed line or column.

## Read document diagnostic occurrences

Call `Diagnostic::user_event()` on a composition, schema, list, or reference
report to inspect the classified view alongside the existing diagnostic.
Classification follows the checker that established the problem. For example:

| Authored input or verdict | Classification | Preserved facts |
| --- | --- | --- |
| `port: nope` against a number declaration | `parameters/invalid-type` | property pointer and schema declaration |
| A malformed schema declaration | `schema/malformed` | declaration property and source |
| `[Guide](./gone.md)` | `link/missing-file` | exact reference and checked candidates |
| A valid link that can only keep its absolute destination | `link/not-portable` | unchanged destination and portability limitation |
| `![Logo](./gone.png)` | `image/missing-file` | exact image target |
| `::file ./gone.md` | `transclude/missing-file` | inclusion location and supplier |
| `::file ./child.md mystery=true` | `directive/invalid-option` | directive and ignored option |
| `::file {{ optional_target }}` with a null target | `transclude/missing` | skipped directive and target expression |
| `::file ./notes.md when="false"` | `condition/always-false` | the condition's directive in `detail.directive` |
| `::file-links ./none-*.md` with no matches in permissive mode | `transclude/missing` | skipped directive and search pattern |
| A list row without its required name | `list/missing` | row, key, and list property pointer |
| Multiple H1 headings | `heading/conflict` | heading and source line |

An unknown directive option normally leaves the directive in effect. To stop
on that warning, run `md compose page.md --deny directive/invalid-option`.
The `failed` handler can check the classification and read the ignored option.

```yaml
failed:
    - when: "err.code == 'directive/invalid-option'"
      then:
          - info: "Check the option {{ err.detail.option }}."
```

A `when=` that can never be true on an inclusion, or on a `::block`,
`::map`, or `::filter` that holds one, is the warning
`condition/always-false`. It is placed at the condition as written, and
`err.detail.directive` names the directive that owns it: `file`, `code`,
`url`, `block`, `map`, or `filter`. A condition is constant only when it
reads no property or global, calls no function, and is not built by
interpolation, such as `false` or `1 > 2`. Composition reports it once per
authored condition and leaves the inclusion out; see
[Conditions that are always false](../transclusion/block-transclusion.md#conditions-that-are-always-false).

The warning keeps a successful exit. To stop on it instead, deny its code:

```sh
md compose doc.md --deny condition/always-false
```

The denied run fails with the same classified warning and location, and the
document's `failed` handler receives it:

```yaml
failed:
    - when: "err.code == 'condition/always-false'"
      then:
          - warn: "Remove the dead {{ err.detail.directive }} guard; it is always false."
```

`failed` is the event `md compose` raises. In a document Claudine runs, the
same handler is written under `failure:`, Claudine's name for that event,
with the same `when:` condition.

One validation problem produces one event, in the validator's existing order.
`detail.via` retains a proven `frontmatter`, `with`, `setter`, `directive_set`,
`lifecycle_set`, `lifecycle_action`, `parent`, `state`, `data`, or `default`
source, with `supplier_action`, `supplier_key`, `supplier_event`, and
`setter_argument` naming the action, key, event, or argument it proves; an inserted schema default is `schema-default`. Hosts mark a named `Supplier` with `SupplySite` where they
choose the winning value; an unspecified caller stays `caller`.
`Supplier::with_origin` independently records who supplied it: a command-line
setter has origin `caller`, while an authored lifecycle setter has origin
`author`, even though both use `via: setter`. A supplier's
proven position locates the event without borrowing the displaced value's line.
Schema defaults retain `detail.schema_default` with the property, schema
pointer, and schema file when known. A loaded data problem keeps its data
pointer and position in `detail.data_location`, separately from the authored
call location. A refused schema read retains `detail.grants_needed`; capturing
an event neither grants the read nor runs the slot again. A slot result with
the wrong shape uses `schema/invalid-type`; a slot expression that fails uses
its typed `expression/*` classification.

Reference projections reuse the issue's captured occurrence across clones and
legacy/rich report views. `detail.base`, `detail.resolved`,
`detail.searched`, and `detail.suggestions` carry the base directory, the
resolved or searched candidate paths, and spelling suggestions. No
candidate is selected automatically. A failed fragment-target load keeps its
typed immediate cause, such as `frontmatter/malformed`, instead of trying to
recover a classification from its displayed error text. Context-availability
and disabled remote-check notices keep their existing routine contract.

The producer decides whether a warning raises an event. Partial context
captures, skipped out-of-tree symlinks, and volatile shell-cache notices retain
their existing warning records. They can still be selected by `--deny all`
where the command checks those warnings.

DMLS attaches document events as `data.user_event` while preserving each
published diagnostic's protocol severity, source range, related positions,
and code-action payload. The published code comes from the finished event.
Read `data.user_event.message` for the prepared Markdown. Hover shows the
entry's human view: that message plus any excerpt its template places, cut
from the source retained with the published document version. Passive checks
set `detail.certain: false`. An
observed worker result retains the certainty of the check that ran. Reusing
one analysis snapshot reuses its captured occurrences. A host retaining a more
precise checker-proven source can call `EventOccurrence::pin_location()` before
adding its wrapper evidence; subsequent legacy placement keeps that source. None of these adapters
composes a message body as a document or repeats a source read.

## Read blast-radius findings

A repository blast-radius report (`darkmatter::blast_radius`) carries two
kinds of `blast-radius/*` event. A finding about one entry of a document's
`blast-radius` frontmatter list is located at that YAML list item, or at the
`blast-radius` key when the whole field is wrong, and the report is still
produced. A fatal error means no report was produced at all; the symbol
functions (`get_symbols()`, `find_symbol()`, `get_public_symbols()`) fail
with the last two codes below.

| Code | Severity | When | Detail |
| --- | --- | --- | --- |
| `blast-radius/malformed-entry` | error | the entry, or the whole field, is not a well-formed entry | `entry`, `path`, `reason` |
| `blast-radius/missing-symbol` | error | a name matches no declaration at the base or in the working tree | `entry`, `path` |
| `blast-radius/ambiguous-symbol` | error | a name matches more than one declaration on one side | `entry`, `path`, `side`, `candidates` |
| `blast-radius/missing-path` | error | a path or glob matches no file on either side | `entry`, `path` |
| `blast-radius/outdated-entry` | warn | the entry matches only at the base: the change removed or moved its target | `entry`, `path`, `side` (`base`) |
| `blast-radius/uncheckable-entry` | warn | the entry could not be judged | `entry`, `path`, `reason` |
| `blast-radius/no-checkout` | error | no Git checkout contains the requested directory | `path` |
| `blast-radius/invalid-base` | error | the base selects no local commit | `requested`, `reason` |
| `blast-radius/git-observation-failed` | error | the working tree or base could not be read | `reason` |
| `blast-radius/invalid-document-root` | error | an explicit document root cannot be scanned | `root`, `reason` |
| `blast-radius/listing-invalid` | error | a structured test listing could not be decoded | `launch_directory`, `reason`, `location` |
| `blast-radius/invalid-symbol-query` | error | a symbol function's query is not a valid glob, `path-glob#name-glob`, or `{name}` object | `query`, `reason` |
| `blast-radius/symbol-index-unavailable` | error | the symbol index cannot be opened | `reason` |

`entry` is the item as written (a value that is not a string is rendered as
text), and `path` is the repository-relative file the entry names, absent when
it names none. Each `reason` is a token to compare:

- `malformed-entry`: `not_a_list` (the field itself, located at its key),
  `not_a_string`, `empty`, `empty_path` (`#Name`), `empty_name` (`path#`),
  `fragment_on_glob` (`src/**/*.rs#Name`: `path#Name` needs one literal file),
  `invalid_glob`, `invalid_path`.
- `uncheckable-entry`: `read_denied`, `read_failed`, `grammar_unavailable`,
  `scope_unavailable`, `outside_checkout`.
- `invalid-base`: `unresolved_reference`, `non_commit_reference`,
  `no_upstream`, `detached_head`, `unborn_head`, `missing_base_ref`,
  `base_ref_not_symbolic`, `no_merge_base`, `incomplete_history`,
  `multiple_merge_bases`. Every one is fixed by supplying an existing local
  ref; nothing is fetched.
- `git-observation-failed`: `bare_repository`, `merge_conflicts`,
  `base_object_unreadable`, `ownership_unverifiable`, `backend`.
- `invalid-document-root`: `not_found`, `not_a_directory`,
  `outside_checkout`, `read_denied`.
- `invalid-symbol-query`: `empty`, `not_a_query`, `missing_name`,
  `unknown_key`, `empty_path` (`#Name`), `empty_name` (`src/**#`),
  `invalid_name_glob`, `invalid_path_glob` (also a path glob that leaves the
  checkout). `query` is the query as written; an object is spelled as JSON.
- `symbol-index-unavailable`: `no_database_path` (`TREE_HUGGER_DB` is empty,
  or unset with no home directory), `open_failed`. The failure is a
  recoverable read failure, so `try(get_public_symbols(), [])` gives `[]`.
- `listing-invalid`: an open token from the listing decoder, such as
  `duplicate_key`, `trailing_content`, `wrong_type`, `missing_field`, or
  `conflicting_binary`; `location` is a JSON pointer into the listing.

`candidates` on `ambiguous-symbol` lists every declaration the name matches on
`side` (`current` for the working tree, `base` for the base commit), in report
order:

```json
{
  "code": "blast-radius/ambiguous-symbol",
  "detail": {
    "entry": "Event",
    "side": "current",
    "candidates": [
      { "qualified_name": "record::Event", "kind": "struct", "path": "lib/src/record.rs",
        "span": { "line": 12, "column": 1, "end_line": 20, "end_column": 2 } },
      { "qualified_name": "lifecycle::Event", "kind": "enum", "path": "lib/src/lifecycle.rs",
        "span": { "line": 40, "column": 1, "end_line": 52, "end_column": 2 } }
    ]
  }
}
```

A host builds these records with `entry_diagnostic` (an `EntrySite` names the
document, its text, and the byte range of the list item), `error_diagnostic`
(a `BlastRadiusError`), `symbol_error_diagnostic` (a `SymbolQueryError`), and
`listing_invalid_diagnostic`. The message is the code's template; the record
carries only the facts above.

A failed `blast_radius()` or symbol-function call in a composed document
carries the same code and detail, plus the expression-site facts every
failed call carries (`expression`, `via`, `property`, `certain`). It reaches
the document's failure handler, so an author can tell a bad base apart from a
missing checkout:

```yaml
failure:
    - when: "err.code == 'blast-radius/invalid-base'"
      then:
          - warn: "Base {{ err.detail.requested }} is not a local commit ({{ err.detail.reason }})."
```

An authored finding is a report diagnostic, not a failure: it reaches a
handler only where a host delivers report diagnostics as events. Such a
handler matches the code and reads `err.detail.entry` for the item to fix:

```yaml
failure:
    - when: "err.code == 'blast-radius/missing-symbol'"
      then:
          - warn: "Fix or remove the blast-radius entry {{ err.detail.entry }}."
```

## Read execution and provider occurrences

Execution projections use the typed failure and the operation that established
it. A shell denial is `shell/not-approved/rejected`; a command without an
available approver is `shell/not-approved/non-interactive`. A lifecycle action
that fails can retain the command's `shell/failed` occurrence as its immediate
cause. Capturing either event does not run another action or change cleanup.

Claudine's `CompositionError::user_event_occurrence()` reuses the selected
finding of a collected check and the Darkmatter occurrence of a document
wrapper. Each discarded optional input keeps its validation problem's code and
typed operands, with `severity: warn` and `detail.consequence: dropped`.
`detail.property` is the top-level property the run discarded. When the
refused part lies inside that value, `detail.pointer` is its JSON pointer: the
refused member (`/config/size`), or the undeclared, removed, or missing key
itself (`/settings/keeep`). An undeclared key adds `offending_properties` and,
when one declared key is close, `suggestions`; a removed key adds the schema
author's `replacement`; a wrong type or broken rule adds `keyword` or
`validator_message`, which holds only the validator's words. The template
names the member in the title and message and says which optional value was
discarded. A predicted preflight
problem carries `detail.certain: false` independently of severity.

Provider signals are captured at observation in `ObservedSignal` and shared
with live and final reporting. `agent/rate-limited` means a short request
throttle; `agent/plan-capped`, optionally narrowed to `5-hour` or `weekly`,
means an account usage window. Only a typed billing-exhaustion signal produces
`agent/out-of-credit`. A nonzero provider exit without a narrower signal uses
`agent/exited`. A known reset and delay produce the later usable `retry_at`;
invalid timing inputs do not invent a retry time.

Live Claudine task, prep, and loop wrappers carry the original observation.
A native diagnostic snapshot can restore an event when it retains a specific
verdict, such as a plan cap with a weekly window. A broad saved filesystem
error without a known operation preserves its native record. A restored event
uses the restoration time and can retain its immediate typed cause.

Generic I/O retains the limits of the evidence: `system/network/failed` does
not claim a timeout, HTTP response, or failed connection, and
`system/file/not-allowed` does not claim an unproved read or write operation.
An established operation uses `system/file/not-readable` or
`system/file/not-writable`. Unavailable provider identities remain omitted.

For example, `set_frontmatter` on a missing file reports a read failure with
`detail.reason: effect_read`, `detail.operation: read`, `detail.io_kind:
not_found`, the file in `detail.path`, and the operating system's own message
in `detail.os_error`. `append_line` on a directory reports a write failure. If an editor cannot
create a file, its lifecycle failure carries the write error in `err.cause`.
If a schema read cannot be approved because its prompt fails, the
`schema/not-approved` event has a cause with `detail.stream` set to `stdin`
for an answer read or `stderr` for a prompt write. Its cause identifies the
stream without assigning the failure to a file.

### Match shell, file, network, and internal failures

These codes describe what happened while a run executed something: a shell
command, a file read or write, a network request, an editor, or a check inside
the tool itself. Each record names the failure with a `detail.reason` token and
puts every value the failure involved in its own typed fact, so a `failure`
handler never has to read the message.

| Code | `detail.reason` tokens | Other facts in `err.detail` |
| --- | --- | --- |
| `shell/failed` | `execution_failed`, `command_not_found`, `spawn_failed`, `wait_failed`, `isolation_failed`, `resolution_failed`, `approval_closed` | `command`, `exit_code`, `stderr`, `os_error`, `property`, `via` |
| `shell/timed-out` | `timeout` | `command`, `timeout_ms`, `recovery` (`empty_string` when the timeout was tolerated), `property`, `via` |
| `shell/malformed` | `parse_directive`, `shell_block_parse`, `template_grammar`, `template_target`, `dynamic_command_shape`, `unevaluated_dependency_shape`, `invalid_suffix` | `command`, `syntax` and its operands, `suffix_failure`, `suffix`, `other_suffix`, `grammar`, `target_failure`, `program`, `path`, `extension`, `os_error`, `name`, `dependency`, `property`, `via` |
| `shell/not-approved/rejected` | `denied`, `blacklisted` | `command`, `property`, `via` |
| `shell/not-approved/non-interactive` | `approval_required`, `skipped_in_dry_run`, `approval_changed` | `command`, `property`, `via`, `suggested_rules[].rules`, `save_target`, `exclusion.{entry,file,revision}`, and for `approval_changed`: `approved`, `resolved`, `changed[]` |
| `shell/allowlist/malformed` | `empty_shell_rule`, `invalid_shell_rule`, `no_command`, `schema_violation`, `unknown_setting`, `unknown_nested_setting` | `property`, `value`, `name`, `target`, `revision`, `validator_message`, and for `invalid_shell_rule`: `failure` (`unknown_form`, `template_shape`), `shape_failure`, `grammar`, `character`, `placeholder_type` |
| `system/file/not-readable` | listed by producer [below](#reason-tokens-of-the-file-codes) | `operation`, `path` or `stream`, `io_kind`, `os_error`, `git_error`, `reference`, `construct`, `failure`, `consequence`, `stage`, `pointer`, `via`, `property`, `name`, `revision`, `target`, `directive`, `validation_problems[]` |
| `system/file/not-writable` | listed by producer [below](#reason-tokens-of-the-file-codes) | `operation`, `path` or `stream`, `io_kind`, `os_error`, `save_failure`, `write_failure` |
| `system/file/not-allowed` | listed by producer [below](#reason-tokens-of-the-file-codes) | `operation`, `path`, `root`, `io_kind`, `os_error` |
| `system/file/unrepresentable-reference` | none: the code alone names the failure | `destination`, `property`, `reference` |
| `system/network/error-response` | `http_status`, `redirect_blocked`, `invalid_header`; from a provider signal: `provider_overloaded`, `retries_exhausted` | `url`, `host`, `status_code`, `redirect_location`, `header`, `operation`, `construct`, `attempts` |
| `system/network/slow` | `timeout` | `url`, `host`, `timeout_ms`, `operation`, `construct`, `attempts` |
| `system/network/unreachable` | `connect_failed`, `remote_unreachable` | `url`, `host`, `operation`, `construct`, `via`, `attempts` |
| `system/network/failed` | `request_failed`, `body_read_failed`, `client_build`; from a provider signal that carried no HTTP status: `provider_overloaded`, `retries_exhausted`; from a provider run's error label: `capacity_limit`, `api_failure` | `url`, `host`, `operation`, `construct`, `status_code`, `attempts`, `exit_code`, `line_shown` |
| `system/program/launch-failed` | `no_editor_found`, `configured_editor_missing`, `configured_editor_cannot_wait`, `no_matching_editor`, `editor_non_zero_exit`, `editor_launch_failed`, `editor_io` | `operation`, `step`, `variable`, `command`, `editor`, `requested`, `exit_code`, `path`, `io_kind`, `os_error` |
| `session/interrupted` | `user_interrupt`, `editor_cancelled`, `autocomplete_cancelled`; from a provider: `interrupted` (a signal or a run's error label), `provider_interrupted` (a restored snapshot) | `operation`, `path`, `signal`, `exit_code`, `line_shown` |
| `internal/bug` | none: `detail.invariant` names the check that failed, as a snake_case token such as `shell_not_pre_approved` or `unclassified_error` | `operation`, `name`, `expression`, `command`, `property`, `group` |

Every code above except `system/file/unrepresentable-reference` also
declares `certain`, which says whether the failure is proven rather than
inferred. Every code except those two, `shell/allowlist/malformed`, and
`internal/bug` declares `provider` and `provider_message` for a failure that
an agent provider reported. Every `shell/*` code always carries a
`reason`, and `internal/bug` always carries an `invariant`. On the
`system/*` codes and `session/interrupted` the token can be absent, so name
the code in the condition as well as the token.

The only free text in these records is quoted from outside the tool and has a
name that says so: `stderr` (what the command wrote), `os_error` (the
operating system's message), `git_error` (Git's message about a repository it
could not read), `parser_message`, `validator_message`, and
`provider_message`. Match on the token and the typed facts, and print a
quotation only to show it to a person.

Three refusals Darkmatter reaches itself send a second token in place of a
quotation:

| Code and reason | Token | Operands |
| --- | --- | --- |
| `transclude/*`, a remote read Darkmatter refused before any request | `remote_failure`: `invalid_utf8`, `denied`, `approval_required`, `invalid_configuration`, `invalid_url`, `not_registered`, `runtime_unavailable` | `url`; `provider_message` is sent only when the HTTP client reported the failure |
| `shell/malformed`, `invalid_suffix` | `suffix_failure`: `duplicate`, `second_result`, `trailing_text`, `empty`, `timeout_zero`, `timeout_not_integer`, `unknown` | `suffix`, `other_suffix` |
| `parameters/invalid-value`, `malformed_stored_hash` | `hash_failure`: `value_type`, `unknown_kind`, `field_type`, `ignored_entry_type`, `missing_field`, `detailed_shape`, `component_count`, `not_a_hash`, `section_level`, `shape_mismatch` | `hash_field`, `hash_value`, `actual_type`, `hash_kind`, `expected_count`, `count` |

A remote read refused because the `permissions` block itself is invalid is
not a transclusion failure at all: the record is that configuration
finding (for example `config/missing-file`), located at the setting. A host
that already reports the finding once for the whole invocation, as Claudine's
dry run does, keeps the read's own `transclude/not-readable` record at the
reference instead, with `remote_failure: invalid_configuration` and the
finding as its `cause`.

`shell/malformed` with `parse_directive` or `shell_block_parse` sends
`syntax`, the grammar rule the text breaks, and that rule's operands; no
sentence travels with it:

| `detail.syntax` | Operands |
| --- | --- |
| `unterminated_quote` | `quote`: `single` or `double` |
| `pipe`, `semicolon`, `input_redirect`, `append_redirect`, `command_substitution`, `empty_command`, `trailing_backslash`, `unterminated_escape`, `unterminated_continuation` | |
| `redirect_descriptor`, `arbitrary_redirect` | `accepted` (the one redirect allowed), or `target` and `stream` |
| `missing_command_after_operator`, `missing_command_before_operator`, `no_command_after_options` | `operator` |
| `single_command_only` | `operator`: the chain operator or redirection written where one command is read |
| `option_arity`, `timeout_not_integer`, `timeout_zero`, `timeout_not_last`, `exit_code_not_integer` | `option`, `count`, `value` |
| `interpolation_changed_shape`, `interpolated_text_unparsed`, `executable_from_interpolation`, `template_without_placeholder` | `change` (`action_count`, `operator`, `executable`) with `count_before` and `count_after`, `action`, `before` and `after` |
| `ternary_condition_empty`, `ternary_missing_colon`, `ternary_branch_shape`, `ternary_nested`, `ternary_condition_unparsed`, `ternary_branch_unparsed` | `branch`, `resolved` |
| `no_command`, `survived_expansion`, `missing_closing_paren`, `not_whole_value` | |
| `block_flag_syntax`, `block_identifier_expected`, `block_colon_for_equals`, `block_missing_equals`, `block_option_value`, `block_unknown_option`, `block_pair_expected`, `block_pairs`, `no_cache_not_boolean` | `option`, `value`, `suggestion`, `pair`, `pairing`, `closer`, `opening`, `found` |
| `invalid_suffix` | `suffix_failure`, `suffix`, `other_suffix` |
| `unparsed` | none: a failure of another kind reached the parse boundary |

```yaml
failure:
    - when: "err.code == 'shell/malformed' && err.detail.syntax == 'pipe'"
      warn: "Run the pipeline through a script; a shell value takes one command."
```

#### Reason tokens of the file codes

A file failure can be raised by Darkmatter itself, by the `md` command, by
Claudine, by a signal an agent provider sent, or by a snapshot Claudine saved
and restored after the live error was gone. The token says which, so a
handler can match exactly the failure it knows how to recover from. Each
code's template (`darkmatter/user-events/system/file/<name>/event.md`)
declares the complete list.

| Raised by | `system/file/not-readable` | `system/file/not-writable` | `system/file/not-allowed` |
| --- | --- | --- | --- |
| Darkmatter (composition, lifecycle actions, configuration, links) | `effect_read`, `edit_io`, `edited_file_missing`, `file_load`, `file_links_tree`, `policy_io`, `unreadable`, `committed_tree_unreadable`, `committed_entry_not_a_file`, `no_home_directory`, `not_in_repository`, `target_unreadable`, `manifest_unreadable`, `invalid_reference`, `unreadable_target`, `broken_path`, `invalid_file_reference`, `document_argument`, `probe_failed`, `cwd_unavailable`, `repository_discovery_failed` | `effect_write`, `edit_io`, `policy_io`, `approval_not_saved`, `remote_cache_io` | `outside_mutation_root`, `edit_io` |
| the `md` command | `style_file_read`, `document_input_read`, `document_unopened`, `config_init_read` | `config_write` | |
| Claudine | `file_load`, `invalid_file_reference`, `not_in_repository`, `io_error`, `config_read`, `database_failed`, `launch_directory_unreadable`, `launch_repository_unreadable`, `system_prompt_file` | `config_write`, `policy_io`, `atomic_write`, `inline_rollback`, `inline_baseline`, `linking_failed`, `system_prompt_file` | `io_error`, `insufficient_permissions`, `system_prompt_file` |
| a provider signal | `permission_denied_read` | `permission_denied_write` | |
| a restored snapshot | `io_read_failed`, `io_permission_denied` | `io_write_failed`, `io_permission_denied` | `io_permission_denied` |

`system/file/unrepresentable-reference` is raised before a lifecycle action
writes a file value into structured data (`set_frontmatter`,
`merge_frontmatter`, `append_frontmatter`, `prepend_frontmatter`,
`append_jsonl`) when no reference stored in the destination would select the
file the value names. For example, a value found by `%deep.md` under a folder
literally named `{{UNDECLARED_FILE_ROOT}}` cannot be stored, because every
spelling of its path reads that folder name as an environment variable.
Nothing is written. `detail.destination` is the file the action would have
written, `detail.property` is a JSON Pointer to the value inside the written
data (`/spec`, `/files/0`), and `detail.reference` is the file reference as
the author wrote it. `err.location` is the action.

The handlers a document most often needs match `effect_read` and
`effect_write` (a lifecycle file action), `edit_io` (an `edit` action),
`file_load` (a document or transcluded file), and `outside_mutation_root`.

```yaml
failure:
    # A command that ran and exited with a failure status.
    - when: "err.code == 'shell/failed' && err.detail.reason == 'execution_failed'"
      warn: "`{{ err.detail.command }}` exited with status {{ err.detail.exit_code }}"
    # A command that needs approval this run could not ask for.
    - when: "err.code == 'shell/not-approved/non-interactive' && err.detail.reason == 'approval_required'"
      warn: "Approve `{{ err.detail.command }}` in permissions.shell-commands, then run again."
    # A file action that could not read its file.
    - when: "err.code == 'system/file/not-readable' && err.detail.reason == 'effect_read'"
      warn: "Could not read {{ err.detail.path }} ({{ err.detail.io_kind }})"
    # A write outside the folder the run may change.
    - when: "err.code == 'system/file/not-allowed' && err.detail.reason == 'outside_mutation_root'"
      warn: "{{ err.detail.path }} is outside {{ err.detail.root }}"
    # A file value no stored reference can name; nothing was written.
    - when: "err.code == 'system/file/unrepresentable-reference'"
      warn: "{{ err.detail.reference }} cannot be stored at {{ err.detail.property }} in {{ err.detail.destination }}"
    # A server that answered with an error status.
    - when: "err.code == 'system/network/error-response' && err.detail.status_code == 429"
      warn: "{{ err.detail.url }} is rate limiting requests"
    # A defect in the tool: report the check's name.
    - when: "err.code == 'internal/bug'"
      error: "Internal check failed: {{ err.detail.invariant }}"
```

A failed lifecycle `edit` or `shell` action reports `lifecycle/failed` and
keeps one of these records as `err.cause`, so the same facts are read as
`err.cause.detail.reason`, `err.cause.detail.exit_code`, and so on.

A guard also gives those facts their types. A document whose handler misuses
one is refused before any of its actions runs, and the editor shows the same
error:

```yaml
failed:
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
      then:
        - warn: "The command exited with {{ err.cause.detail.exit_code }}."  # a whole number
        - warn: "{{ keys(err.cause.detail.exit_code) }}"                     # refused: `keys` takes an object
```

Guard each record you read. `err.code` says nothing about `err.cause`, and
without a guard a detail fact has no known type, so nothing about it is
refused.

### Match provider and session failures

These codes describe what an agent provider did during a run that Claudine
started: it throttled a request, ran out of plan allowance or credit, refused
to authorize, exited, went silent, repeated itself, or stopped short. `md`
never raises them. Each record names the verdict with a `detail.reason` token
and carries the provider's own words, when there are any, in
`detail.provider_message`.

The token says what evidence produced the verdict, which is why one code has
several:

- **a provider signal**: the kind of signal Claudine observed while the
  provider ran, such as `rate_limited` or `usage_capped`
- **a run's error label**: the label the finished run reported, such as
  `rate_limit_exceeded` or `step_silence`
- **a restored snapshot**: the code Claudine saved with an earlier failure,
  such as `cap_plan_limit` or `provider_exited`
- **Claudine itself**: the sequence task, loop pass, or launch step that met
  the failure, such as `loop_rate_limited` or `sequence_task_prompt_failed`

| Code | `detail.reason` tokens | Key facts in `err.detail` |
| --- | --- | --- |
| `agent/rate-limited` | signal: `rate_limited`; label: `rate_limit`, `rate_limit_error`, `rate_limit_exceeded`, `too_many_requests`, `resource_exhausted`; snapshot: `cap_rate_limit`; Claudine: `loop_rate_limited` | `status_code`, `reset_at`, `retry_after_ms`, `iteration` |
| `agent/plan-capped`, `agent/plan-capped/5-hour`, `agent/plan-capped/weekly` | signal: `usage_capped`; label: `usage_capped`, `quota_exceeded`, `usage_limit_reached`, `plan_limit`, `insufficient_quota`; snapshot: `cap_plan_limit` | `scope` (`all` or one model), `reset_at`, `limit_ms`, `retry_after_ms` |
| `agent/out-of-credit` | signal: `no_funds`; label: `no_funds`, `billing_error`, `payment_required`, `credit_balance_too_low`; snapshot: `cap_billing` | `url` (where to add credit) |
| `agent/not-authorized` and its children `forbidden`, `invalid-key`, `missing-key`, `logged-out` | signal: `auth_invalid`; label: `unauthorized`, `authentication_error`, `authentication_failed`, `auth_error`, `account_suspended`, `forbidden`, `permission_denied`, `permission_error`, `forbidden_error`, `access_denied`, `invalid_api_key`, `missing_api_key`, `logged_out`; snapshot: `auth_invalid`, `auth_permission` | `auth_kind`, `expired`, `line_shown` |
| `agent/exited` | label: `agent_failure`; snapshot: `provider_exited`; Claudine: `sequence_task_prompt_failed`, `loop_iteration_failed` | `exit_code`, `task`, `target`, `iteration`, `exit_reason`, `line_shown` |
| `agent/launch-failed` | label: `launch_failed`; snapshot: `provider_launch_failed`, `provider_overlay_failed`; Claudine: `provider_overlay_failed`, `sequence_task_prompt_launch` | `operation`, `activation`, `os_error`, `task`, `target` |
| `agent/malformed` | signal or label: `repeated_stream_error`; snapshot: `provider_stream_error`; Claudine: `adapter` | `count`; for `adapter`: `failure` (`missing_field`, `invalid_field_type`, `unknown_event`, `response_not_supported`, `unclassified`), `field`, `expected_type`, `event`, `provider` |
| `session/timed-out/silence` | signal: `step_timeout`, `stalled_generation`; label: `step_timeout`, `step_silence`, `stalled_generation`; snapshot: `timeout_step_silence` | `line_shown` |
| `session/timed-out/wall-clock` | signal: `timeout`, `session_time_limit_reached`; label: `timeout`; snapshot: `timeout_wall_clock` | `limit_ms`, `line_shown` |
| `session/runaway/exit-pattern` | signal or label: `exit_expression`; snapshot: `runaway_exit_expression` | `pattern`, `scope` |
| `session/runaway/repeating` | `runaway_repetition` | `cycle_len`, `repeats` |
| `session/runaway/too-much-output` | `runaway_volume` | `lines`, `bytes` |
| `session/runaway` | Claudine: `sequence_task_shell_runaway` | `task`, `command`, `trip` (`lines` or `bytes`), `observed`, `limit` |
| `session/incomplete` | signal: `turn_limit_reached`, `session_tainted`, `human_input_requested`; label: `incomplete_subagents`; snapshot: `provider_incomplete_subagents` | `limit`, `prompt`, `incomplete_count` |
| `session/context/low` | label: `context_pressure`; snapshot: `provider_context_pressure` | none beyond the run identity; its severity is `warn` |
| `session/conflict` | Claudine: `interactive_timeout_conflict` | `option`, `interactive_source`, `interactive_origin`, `timeout_origin` |

Every code in the table except `session/conflict` also declares the run
identity: `provider`, `model`, `session_id`, `exit_code`, and
`provider_message`. `line_shown` is `true` when the
provider's output already showed its message, so a handler need not print
`provider_message` again.

The codes that report a provider or model that could not be selected
(`agent/missing`, `agent/not-installed`, `agent/unknown`, and
`agent/unsupported`) follow the same rule with their own tokens, such as
`model_required`, `binary_missing`, `single_invalid`, and
`provider_tail_mismatch`. Each template under `darkmatter/user-events/agent/`
declares its complete list.

A dry run's `agent/missing`, `agent/not-installed`, and `agent/unknown`
events also list every place read for a provider as `consulted`, in order.
Each entry has a `source`, a `state` (`not_given`, `not_set`, `chosen`,
`at_launch`, `unusable`), and the `value` written there. An `unusable` entry
adds `why` (`no_provider`, `unknown_provider`, `not_installed`,
`multiple_installed`, `none_installed`), and `not_installed` adds the
`binary` that is not on `PATH`. `see` names the task key (`agent`) that
holds a value the author wrote there instead of in this place, which the
message explains:

```yaml
failure:
  - when: "err.code == 'agent/not-installed' && err.detail.consulted[0].why == 'not_installed'"
    then:
      - say: "{{ err.detail.consulted[0].binary }} is not installed"
```

Timing is typed. `reset_at` is the time the provider says the limit lifts,
`retry_after_ms` is the delay it asks for, and `limit_ms` is the length of a
plan window (`18000000` for five hours, `604800000` for a week) or of a
session's time limit. When either timing fact is usable, `err.retry_at` holds
the earliest time a retry can succeed.

```yaml
failure:
    # A short throttle: wait as long as the provider asks.
    - when: "err.code == 'agent/rate-limited'"
      warn: "{{ err.detail.provider }} is throttling requests ({{ err.detail.reason }}); retry after {{ err.detail.retry_after_ms }} ms"
    # Any plan window, including the 5-hour and weekly children.
    - when: "err.type == 'agent' && err.subtype == 'plan-capped'"
      warn: "The plan allowance is used up until {{ err.detail.reset_at }}"
    # The agent repeated itself until the guard stopped it.
    - when: "err.code == 'session/runaway/repeating'"
      warn: "Stopped after {{ err.detail.repeats }} repeats of a cycle of length {{ err.detail.cycle_len }}"
    # Show what the provider said, unless its output already did.
    - when: "err.code == 'agent/exited' && err.detail.provider_message && !err.detail.line_shown"
      warn: "{{ err.detail.provider }} reported: {{ err.detail.provider_message }}"
```

`user_events::migration::CROSSWALK` lists exact selector expansions from the
legacy inventories. For example, the retired undeclared-property selector expands
to both `interpolate/undefined-untyped` and `condition/undefined-untyped`.
Routine notices and command results keep their existing contracts. The CLI,
handler selectors, editor and public reports all use the classified contract.

## Tell refused arguments and agent results apart

Three families report a refused command line or a result the run cannot use.
Each record carries a `detail.reason` token that names exactly what went
wrong, so a handler matches the token instead of the message text:

| Code | Example `detail.reason` tokens | Typed facts beside the token |
| --- | --- | --- |
| `command/invalid-value` | `index_out_of_range`, `missing_file`, `invalid_duration`, `inline_compose_sequence`, `ambiguous_switch`, `tail_mismatch` | `option`, `value`, `property`, `count`, `maximum`, `provider`, `readings[]`, … |
| `command/invalid-type`, `command/malformed`, `command/malformed-url` | `not_markdown`, `set_not_object`, `duplicate_key`, `set_malformed`, `invalid_url`, `unsupported_scheme` | `reference`, `key`, `property`, `scheme`, `url`, `parser_message` |
| `output/*`, `changes/*` | `completion_schema`, `agent_frontmatter_rejected`, `body_empty`, `body_unchanged`, `output_missing`, `changes_unexpected` | `problems[]`, `cause`, `provider`, `model`, `exit_code`, `provider_message` |

Free text appears only as a named quotation: `parser_message` (a parser's
words, with the line and column it wrote; a log entry leaves those out),
`provider_message` (what the agent CLI reported), `validator_message`
(a schema rule with no typed operand), or `description`. An empty body and an
unchanged body are separate codes, `output/empty` and `output/unchanged`, and a
completion-schema failure lists its problems in order under `problems[]`, each
with its `property`, `kind` (`missing` or `invalid`), and problem `reason`. A
key the schema does not declare or has removed is named by its own dotted path
(`settings.keeep`, never the object that holds it) and carries `suggestions`
(the declared key it most likely meant) or `replacement` (the schema author's
`removed(…)` text).

For example, a document can stop quietly when the agent leaves its body as it
was, and name each property a completion schema still needs:

```yaml
failure:
    - when: "err.code == 'output/unchanged' && err.detail.reason == 'body_unchanged'"
      then:
          - warn: "The agent made no change; nothing was saved."
    - when: "err.detail.reason == 'completion_schema'"
      then:
          - warn: "Still missing: {{ as_csv(map(filter(err.detail.problems, p => p.kind == 'missing'), p => p.property)) }}"
```

`output/required-property` reports a completion problem found **before** the
agent runs. A `required` property that is not `eager` is due only at the
completion check, so Claudine reads the prompt's lifecycle ahead of time to
see whether anything writes it. The record has no `reason`; its `detail`
holds three typed facts:

| Field | Values | Meaning |
| --- | --- | --- |
| `property` | a top-level property name | the required property the completion check judges |
| `problem` | `missing`, `invalid` | the property is absent, or holds a value its declaration refuses |
| `certainty` | `certain`, `possible` | the available facts prove the problem, or only allow it |

When `claudine compose` can prove a property will be missing, it refuses the
run before the provider starts, and the document's `blocked` stack receives
the record. Everywhere else (a merely possible problem, an inline prompt,
`claudine … --dry-run`, `md schema validate`, and DMLS) it is a warning. A
provider result that then fails the completion check is still
`output/invalid-value` in `failure`.

```yaml
blocked:
    - when: "err.code == 'output/required-property' && err.detail.certainty == 'certain'"
      then:
          - say: "Nothing sets {{ err.detail.property }} before the run ends; pass it at launch."
```

## Handle a remote check failure

A received HTTP response differs from a timeout or a refused connection. For
example, a document can handle a missing remote page by its status code:

```yaml
failed:
    - when: "err.code == 'system/network/error-response' && err.detail.status_code == 404"
      then:
          - warn: "Check the published URL: {{ err.detail.url }}"
    - when: "err.code == 'system/network/slow'"
      then:
          - warn: "The check exceeded {{ err.detail.timeout_ms }} ms; retry when the service responds."
```

Claudine uses `failure` for the same event record. A connection refusal uses
`system/network/unreachable`; other transport failures use
`system/network/failed`. Timeout and connection events have transient disposition.
A retry handler still decides whether retrying is appropriate and honors
`err.retry_at` when the source supplied it.

An `http_post` failure identifies `post` in `detail.operation`. A rejected
HTTP response retains its status and URL. An unsupported scheme such as
`ftp` produces `command/malformed-url` with `detail.scheme: ftp`.

## Render an entry for each reader

`user_events::presentation::LogEntry` presents a captured occurrence without
reading its source again. The title, classification, severity, Markdown body,
placed excerpts, proven location, and related positions use one structured
`StatusBlock`. Source text appears only where the template places it with
`::code`: the entry shows the excerpt at that point in the body, cut from
source captured at observation. An entry whose template places no excerpt
shows its location links and no source lines. Terminal and HTML rendering
share that tree; links, lists, and
code blocks retain their structure. Plain output includes the severity as text,
and the rectangle marker and body bar use the severity color where supported.

```rust
use darkmatter::user_events::presentation::LogEntry;
use biscuit_terminal::components::renderable::TerminalRenderable;
use renderable::browser::BrowserRenderable;

let entry = LogEntry::new(&occurrence, Some(launch_directory));
let terminal_text = entry.render(&destination_terminal);
let html = entry.render_html_fragment().render();
let editor_markdown = entry.markdown();
let editor_plain_text = entry.plain();
let data = serde_json::to_value(&entry)?;
```

Choose the terminal profile and width for the stream receiving the entry.
A host that reports a failure immediately and later propagates it can call
`occurrence.claim_terminal_delivery()` at emission. Its first call returns true;
clones and placement refinements share that claim. Rendering and serialization
do not claim delivery, and a new occurrence remains independently deliverable.

A plain profile disables terminal formatting. An unlimited width adds no
right-side fill. Supplied values stay literal, even when they contain Markdown,
HTML, or expression syntax. A supplied value without a proven authored position
shows its file when known and has no invented excerpt.

Call `.with_timestamps(true)` to show the event's occurrence time in the header
using the local timezone. `.with_time_offset(offset)` pins the display offset
for a reproducible rendering. A timestamp that does not fit beside the header
wraps onto another line. The serialized event always retains the original UTC
`at`; the display setting changes no facts. Use `md --timestamps` for human entries; Claudine enables header times
for its user entries. Markdown and data stdout remain unchanged.

DMLS prepares Markdown or plain event hovers according to the client's first
supported `textDocument.hover.contentFormat` preference. Missing advertisement
uses plain text for event hovers. The router retains occurrences with the
published document version and range, replaces them on refresh and clears
them on close. It chooses the narrowest matching range, then publication
order. Without a current event it uses the existing hover provider. Protocol
ranges, related positions, severity and code-action data remain intact.

### What each reader receives

Every reader gets the same title, prose, facts, classification, and time.
Only the human views add source text:

| Reader | Title and prose | Placed excerpt | Where the site is named |
| --- | --- | --- | --- |
| JSON record (`md --output json`, `serde_json::to_value(&entry)`, DMLS `data.user_event`) | yes | never | the `location` object |
| lifecycle `err` (`err.title`, `err.message`) | yes | never | `err.location` |
| terminal, HTML, editor Markdown, editor plain text | yes | where the template placed it, when source was captured | the file's name, as a link, above each excerpt, or below the body when none is placed; never a line or column number |

For a removed `pre_checks` key, a person sees the excerpt:

```text
■ Error: Removed Parameter: pre_checks (parameters/removed)
┃
┃ `pre_checks` has been removed. Run checks in the initialize or start lifecycle event
┃ instead.
┃
┃ doc.md
┃
┃   ---
┃ ▶ pre_checks:
┃   ^^^^^^^^^^^
┃ ▶   - command: test
┃   ^^^^^^^^^^^^^^^^^
┃   ---
```

A program and a lifecycle handler receive the prose alone, with no source
text and no `::code` line (abridged):

```json
{
  "code": "parameters/removed",
  "title": "Removed Parameter: pre_checks",
  "message": "`pre_checks` has been removed. Run checks in the initialize or start lifecycle event instead.",
  "location": { "file": "doc.md", "line": 2 },
  "detail": { "reason": "removed_validation_key", "property": "pre_checks", "certain": true }
}
```

A location that a placed excerpt already links is not linked a second time
below the body. The four human views show the same prose and the same
excerpt lines in the same order; glyphs, wrapping, and links follow each
target. [From capture to each reader](#from-capture-to-each-reader) shows the
path.

Generate a deterministic comparison with
`cargo run -p darkmatter --example user_event_gallery` from the repository root.
`just user-event-catalog --write` also refreshes the package's stable gallery
golden; its L1 test compares every rendered projection against that artifact.
The example embeds its catalog, uses a fixed clock, timezone offset, and width,
and prints terminal, HTML, JSON, and the same classified `err` record exposed to lifecycle handlers.

## Author and verify a template

Create `darkmatter/user-events/<classification-prefix>/event.md`. A template
contains a title, default severity, a closed inline detail declaration, example
facts, and a Markdown message body. The title and body write every word of the
message: what happened, in the author's terms, and a remedy specific to this
code. The producer supplies only facts. The title names the thing involved
whenever the event knows it ("Removed Parameter: pre_checks").

A fact is a value with a type: a name, a count, a path, a list of changed
settings, or a `reason` token that names which case applies. A sentence is
never a fact. Compare what a producer may send:

```yaml
# Facts: the template chooses the words.
detail: {reason: removed_validation_key, property: pre_checks}

# Refused: prose the producer wrote. No template declares `hint`, `notes`,
# `explanation`, or a sentence in `reason`.
detail: {reason: "the key `pre_checks` was removed", hint: "use initialize"}
```

One kind of text is a fact: words quoted from outside the tool or from
something an author wrote. Declare it under a name that says whose words they
are (`os_error`, `provider_message`, `parser_message`, `validator_message`,
`authored_message`, `description`) and show it as a quotation after the
template's own explanation:

```markdown
The file `{{ err.detail.path }}` could not be read.

::block when="err.detail.os_error"
The operating system reported: `{{ err.detail.os_error }}`
::end-block
```

The example must raise a code that selects that exact template. Derived
classification fields, default severity, `app: md`, and absent trail and
related lists are filled for the example; set `app` to show a host-specific
wording. Explicit null is invalid unless a detail declaration admits it. A
cause example uses its own classification to select the embedded detail
declaration and severity default. Nested causes are refused.

```markdown
---
title: "Undefined Variable: {{ err.detail.name }}"
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        name: string(required)
        suggestion: string
example:
    code: interpolate/undefined-untyped
    origin: author
    disposition: correctable
    at: "2026-11-30T09:34:00Z"
    detail: {name: nmae, suggestion: name}
---
While substituting values, Darkmatter found the undefined name `{{ err.detail.name }}`.
```

### Read facts through `err`

A template reads the record exactly as a lifecycle handler does, so an
expression copied from a template works in a `when:` condition:

| Read | Gives |
| --- | --- |
| `err.detail.name` | a declared detail fact |
| `err.code`, `err.type`, `err.subtype`, `err.kind` | the classification |
| `err.app` | the reporting tool: `md`, `claudine`, or `dmls` |
| `err.location.file`, `err.related[0].note` | members of the record |
| `err.cause.code` | the immediate cause's classification |

There is no other root: `detail.name`, `ctx`, `env`, and frontmatter names are
refused with `expression/unknown`. A line or column is never read, and neither
is a whole object that prints one (`err.location`, `err.related`); place the
site with `::code` instead.

The same holds inside `err.detail`, where the declaration decides which
members are source coordinates:

- a number named `line`, `line_number`, or ending in `_line` is one;
- a number named `column`, or ending in `_column`, is one when the same object
  also declares a line.

A coordinate cannot be read in the title, the body, a condition, or a `::map`
item, even in a branch that would not run, and an object that declares
one cannot be printed whole. Declare the coordinate, name it in `detail-usage`
for the report, and name the file or pointer in the sentence:

```md
detail-usage:
    data_location.line: report
    data_location.column: report
…
The failing value is in the data file `{{ err.detail.data_location.file }}`.
```

Anything else is an ordinary fact, whatever it is called: a CSV column ordinal
on an object with no line (`columns[].column`), a byte offset, a count of
output lines (`lines`), or a line of text (`native_line: string`) can be
printed.

A cause's own detail is readable only under a
condition that proves its exact code, such as
`::block when="err.cause.code == 'shell/failed'"`.

### Write the body

The body is Markdown with `{{ … }}` substitutions and three directives. Each
one is checked in every branch before any condition is evaluated, so a
refused construct fails even where it could never run.

**Conditional text.** `::block when="…"` keeps a paragraph or list item only
when its condition holds. Use it to choose wording from a reason token or to
give a host-specific hint:

```markdown
::block when="err.detail.reason == 'break_outside_loop'"
`break` stops a `loop`, but this document is not running inside one.
::end-block

::block when="err.app == 'claudine'"
- Run `claudine errors` to list every code.
::end-block
```

**A line per item.** `::map` repeats its body for each item of a declared
`err.detail` list or of `err.related`, in captured order, with the item bound
to `i`. An empty list renders nothing. It takes only its source: a callback,
options, and a `::map` inside another `::map` are refused. A `::block` may sit
inside the map:

```markdown
::map err.detail.changed
- `{{ i.property }}` changed from `{{ i.before }}` to `{{ i.after }}`.
::end-map
```

**The source excerpt.** `::code {{ err.location }}` places the authored site
as a code block at that point of the message. The target is exactly
`err.location`, `err.related[N]` with a literal index, or
`err.cause.location`. The only option is `context=N`, the number of lines
shown above and below the site (default `2`):

```markdown
`{{ err.detail.property }}` has been removed. Run checks in the `initialize`
or `start` lifecycle event instead.

::code {{ err.location }} context=1
```

| Placement | Shows |
| --- | --- |
| `::code {{ err.location }}` | the event's own site, with two lines of context |
| `::code {{ err.location }} context=0` | the site alone |
| `::code {{ err.related[0] }}` | the first related site, such as an earlier declaration |
| `::code {{ err.cause.location }}` | the site of the immediate cause |

A site is an **anchor**, not a line number: the file the author wrote the
text in, plus either a frontmatter property path (`sequence[2].prompt`) or
the offending source text itself. A property that reached the document from a
parent or a transcluded file points at the file that wrote it.

The excerpt is cut from the source captured when the problem was found, so
rendering never opens a file. It is a highlighted code block under the file's
name. Every line of the site is marked, and so is the exact problem text (see
[How an excerpt looks](./README.md#how-an-excerpt-looks)). No person-facing view
prints a line or column number; the JSON record's `location` holds them. Context
stays inside the authored region: a frontmatter site shows the `---` fences, a body site never shows frontmatter, and blank lines at the
edges are dropped. When nothing was captured for the target (a value supplied
from outside the document, a missing cause or related index), the placement
renders nothing and the entry keeps its normal location. Nothing else adds
source text to an entry: a template that places no excerpt gets location
links only. See
[Excerpts an event message places](./README.md#excerpts-an-event-message-places)
for the rendered result.

**The value as written.** `template_value(err.location)` is the authored,
unevaluated text of the anchored frontmatter value, for quoting in a
sentence. An expression the author wrote stays as written. It is empty when
no source was captured, so guard it:

```markdown
::block when="template_value(err.location)"
You wrote `{{ template_value(err.location) }}`.
::end-block
```

Expressions may call pure built-in functions and use pure operators,
including ternary and short-circuit operators, and constant indexes. Host
functions and any function that reads a file, the network, the environment,
or the clock are refused, as are mutation, dynamic indexes, other
directives, executable fences, HTML, and substitutions in structural
Markdown positions. Plain fenced code and triple-brace escapes stay literal.
Guard an optional field with a conditional:

```markdown
{{ err.detail.suggestion ? "Try " + err.detail.suggestion : "Check the spelling." }}
```

**Inserted values are literal text.** Whatever a fact holds, the reader sees
those characters: a substituted string, a `template_value` quotation, and a
placed excerpt are never parsed again as Markdown, HTML, an expression, or a
directive. Control characters are removed and a newline inside a value
becomes a space. For a fact `name` holding
`[value](https://invalid.example) {{ untouched }} <b>literal</b>`:

```markdown
A substitution reads `{{ err.detail.name }}`, which has no value at run time and no type in the document's `$schema`.
```

```text
┃ A substitution reads `[value](https://invalid.example) {{ untouched }}
┃ <b>literal</b>`, which has no value at run time and no type in the document's
┃ `$schema`.
```

No link, bold text, or second substitution appears in any view. Write the
Markdown you want (backticks, emphasis, list markers) in the template around
the value, never inside the fact.

A refusal carries a registered code and a typed reason token in its
diagnostic data, so tools tell refusals apart without reading the message:

| Refused | Code | Reason |
| --- | --- | --- |
| an expression that does not parse | `expression/malformed` | `invalid_expression` |
| a root other than `err`, an undeclared field, a computed index | `expression/unknown` | `unknown_root`, `undeclared_member` |
| a line or column read (a record location's, or a detail member declared as a source coordinate), a host or effectful call, a substitution in a structural Markdown position or beside HTML | `expression/not-allowed` | `coordinate_read`, `host_call`, `effectful_call`, `unsafe_substitution` |
| a pure function called with the wrong arguments, or `template_value` with anything but `err.location` | `expression/arguments/missing`, `expression/arguments/too-many`, `expression/arguments/invalid-type`, `expression/arguments/invalid-value`, `expression/arguments/ambiguous` | `invalid_arguments` |
| a `::word` line that names no directive | `directive/unknown` | `unknown_directive` |
| a bad `::code` target, a bad `::map` source, an unknown, duplicate, or invalid option, a `::block` without `when` | `directive/invalid-option` | `invalid_target`, `invalid_source`, `unknown_option`, `duplicate_option`, `invalid_context`, `missing_condition` |
| any other directive, a nested `::map`, a `::map` callback | `directive/not-allowed` | `forbidden_directive`, `nested_map`, `map_callback` |
| a `::block` or `::map` that is never closed | `directive/unclosed` | `unclosed` |
| an `::end-block` or `::end-map` that closes nothing | `directive/unopened` | `unopened` |

The declaration checks in
[Account for every declared fact](#account-for-every-declared-fact) add the
`schema/*` rows. Every refusal publishes the same three facts: `reason` (the
token above), `property` (where in the template: `title`, `body`, or a
frontmatter path such as `detail-usage.certain`), and, when the refusal
concerns one, `name` (the field, function, directive, option, or reader
involved). A tool or a lifecycle handler that receives one of these records
tells them apart by code and token, never by message text:

```yaml
failed:
    # A fact the template declares but nobody reads.
    - when: "err.code == 'schema/not-allowed' && err.detail.reason == 'unread_detail'"
      warn: "Read {{ err.detail.name }} in the template, or name its reader in detail-usage."
    # A detail-usage entry for a field that is not declared.
    - when: "err.code == 'schema/unknown' && err.detail.reason == 'unknown_usage_path'"
      warn: "{{ err.detail.property }} names {{ err.detail.name }}, which is not declared."
    # A read of a field the template does not declare.
    - when: "err.code == 'expression/unknown' && err.detail.reason == 'undeclared_member'"
      warn: "Declare {{ err.detail.name }} under $schema.detail."
    # A line number, a host function, or a function that reads something.
    - when: "err.code == 'expression/not-allowed'"
      warn: "{{ err.detail.name }} cannot be used in a template ({{ err.detail.reason }})."
    # A ::code, ::map, or ::block line written the wrong way.
    - when: "err.code == 'directive/invalid-option' && err.detail.reason == 'invalid_target'"
      warn: "::code takes err.location, err.related[N], or err.cause.location."
    # A directive templates do not admit, such as ::file.
    - when: "err.code == 'directive/not-allowed' && err.detail.reason == 'forbidden_directive'"
      warn: "{{ err.detail.name }} is not available in a template."
    # Every template refusal about a directive, whatever its code.
    - when: "err.type == 'directive'"
      warn: "Check the directive in {{ err.detail.property }}."
```

The first six items each match one code and one typed reason. The last
matches a whole family by its type segment; see
[Use the record in a lifecycle](#use-the-record-in-a-lifecycle) for the two
forms.

### Account for every declared fact

`$schema.detail` declares only facts this code's producers actually send.
Each declared field, including each member of a list of objects
(`changed[].property`), must either be read by the title or body (reads in
both branches of a condition and `i.*` reads inside a `::map` count) or be
named in `detail-usage` with the reader that needs it: `lifecycle` for a
handler's `err.detail`, `report` for the machine record.

```yaml
detail-usage:
    certain: lifecycle
```

Keys are paths below `detail`: members are dotted and an element of a list
of objects is written `[]`. A nested object is not one fact; each of its
members is, so each needs its own read or its own entry:

```yaml
detail-usage:
    certain: lifecycle
    schema_default.path: report
    validation_problems[].code: lifecycle
```

Every template is held to this, with no exceptions. Preparation fails, in
`md schema validate`, in the editor, and in `just user-event-catalog
--check`, on any of these:

| Problem | Code | Reason |
| --- | --- | --- |
| a declared fact that is neither read nor listed | `schema/not-allowed` | `unread_detail` |
| an entry for a fact the title or body already reads | `schema/not-allowed` | `read_usage_entry` |
| an entry for a fact no active producer of the code supplies | `schema/not-allowed` | `unproven_usage_entry` |
| an entry whose path is not a declared fact | `schema/unknown` | `unknown_usage_path` |
| a reader other than `lifecycle` or `report` | `schema/unknown` | `unknown_consumer` |
| `detail-usage` that is not a mapping, or a reader that is not text | `schema/invalid-type` | `invalid_detail_usage_shape`, `invalid_consumer_type` |
| a child template that changes an inherited fact's type, constraints, or presence | `schema/conflict` | `inherited_contract_changed` |

The `unproven_usage_entry` check stops a template from keeping an unused
field by writing a reader beside it. It reads the producer index in
`user_events::producer_contracts`, where each entry is proven by a test that
drives the real producer; an example in a template proves nothing.

To add a fact: send it from the producer, declare it in `$schema.detail`,
read it in the body (or list it in `detail-usage`), add its path to the
producer's entry in `producer_contracts`, and extend that entry's test. A
producer that sends a fact the template does not declare fails the closed
schema, and the event falls back to its literal message; fix the producer or
the template, never widen the declaration to make it pass.

### Check a template

The `user-event-template` schema trigger applies the authoring envelope and
keeps `$schema` as declaration data. Its `./user-events/**/event.md` matcher
is relative to the package area containing `schemas/`, following ordinary
trigger path rules. `md schema validate` and DMLS use the same
passive preparation as `PreparedTemplate::parse(prefix, text)`. These checks
parse expressions and validate facts without evaluating expressions or running
document actions. Editor completion exposes event facts and the declared detail
fields. DMLS uses active classifications and retains field `path` and
failure reasons in diagnostic data. It offers facts-only completion in the
title and body without observations or imports from the detail declaration.
In a template the editor completes:

| Where you type | Offered |
| --- | --- |
| `{{ ` in the title or body | `err`, `i` inside a `::map`, the pure built-in functions, and `template_value` |
| `err.`, `err.detail.`, `i.` | the record's members and the declared facts; a location's `line` and `column` are never offered |
| `::` at the start of a body line | `::block`, `::end-block`, `::map`, `::end-map`, `::code` |
| after a `::code {{ … }}` target | `context=` |
| a value under `detail-usage:` | `lifecycle`, `report` |

Each refusal is a diagnostic on the token it names, published under its
registered code with the `reason`, `property`, and `name` facts described
under [Write the body](#write-the-body).
Lifecycle completion uses the classification and each code's declared
[detail fields](#read-a-codes-detail-fields), so opening, editing, or
completing a document prepares no message until a problem is published.
Exact codes expose their detail fields; type-only conditions expose the
intersection across reachable events, narrowed further by subtype and kind.
The outer event and its cause are proved independently. External hosts
continue to use their declared code metadata when no embedded schema exists.

Run these commands from the `darkmatter` directory:

```sh
just user-event-catalog --write
just user-event-catalog --check
md schema validate user-events/interpolate/undefined-untyped/event.md
```

The write recipe regenerates the literal Rust inventory before compilation,
runs schema-writing mode, then rebuilds and checks semantic declarations and
examples against the fresh classification schema. This order lets it repair a
stale schema even when that schema rejects an active example. The check recipe verifies the compiled inventory and committed schema.
The build script rejects invalid or stale paths, including a newly added file
missing from the inventory. After editing shipped schema partials, run
`just shipped-schemas` from the repository root. Required L1 tests run catalog
semantic checks without a separate CI job.

## Use the record in a lifecycle

Darkmatter calls its failure event `failed`, while Claudine calls it `failure`.
Both receive the same finished fields used by machine diagnostics:

```yaml
failed:
    - when: "err.code == 'interpolate/undefined-untyped'"
      warn: "Check the variable {{ err.detail.name }}: {{ err.message }}"
```

`err.message` is the template's prose: the same text as the JSON record's
`message`, with no source excerpt in it (see
[What each reader receives](#what-each-reader-receives)). `err.detail.reason`,
where a code has one, is a token to compare, never a sentence to print as an
explanation.

Use a partial classification condition to include a raisable parent and all
its child codes. Ordinary code equality remains exact:

```yaml
failure:
    - when: "err.type == 'agent' && err.subtype == 'plan-capped'"
      warn: "Account limit; retry no earlier than {{ err.retry_at }}"
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'"
      warn: "Command failed: {{ err.cause.message }}"
```

Read `message`, `location` and explicit `disposition` values instead of the
removed message, category and predicate convenience aliases. `kind` now names
the third classification segment. A cause is optional and cannot nest again.

### Refused lifecycle actions

A lifecycle action written where it cannot run is refused under the
`lifecycle/not-allowed` family. Four refusals have their own codes because
their remedies differ from the rest:

| Code | Raised when | Facts in `err.detail` |
| --- | --- | --- |
| `lifecycle/not-allowed/resume` | a Claudine `resume` would continue a live session after the refreshed document changed what that session was launched with | `changed`: one `{property, before, after}` item per changed launch setting, in comparison order; `before` and `after` appear only when the value is safe to show |
| `lifecycle/not-allowed/resume-setting` | nothing changed, but the provider's resume command cannot carry a launch setting the session was opened with, such as OpenCode with a replaced system prompt | `provider`: the provider whose session would continue; `settings`: the setting names (for example `system_prompt`), sorted, without repeats, and never their values; and when known `property`, `action` (`resume`), `event` |
| `lifecycle/not-allowed/shell` | a `shell` action reaches `initialize`, written there or installed by a `proxy` overlay | `property`, `action` (`shell`), `event` (`initialize`) |
| `lifecycle/not-allowed/shell-call` | a `shell(…)` call builds its command from a value that has none when commands are approved, such as `seq.index` | `property`, `action` (`shell`), `event`, `name` (the value read); `err.cause` is the refused read, an `expression/not-allowed` event with no cause of its own |
| `lifecycle/not-allowed` | any other refused action | `reason`, a token naming the refusal, and when known `property`, `action`, `event` |

`detail.reason` is a token on all five: `resume_incompatible`,
`resume_setting_unsupported`, `initialize_shell`, and `late_bound_shell_call`
for the children, and for the parent one of
`action_placement`, `action_order`, `with_unsupported`,
`function_key_values_unsupported`, `before_preflight`, `break_outside_loop`,
`prep_unavailable`, `edit_unsupported`, `cancellation_recovery`,
`no_live_session`, `setup_recovery_unsupported`, `defer_unsupported`,
`proxy_without_coordinator`, `misplaced_when`, or `loop_write_refused`.
`detail.certain` says whether the refusal is proven rather than inferred.

The `changed[].property` tokens are `provider`, `model`, `binary`,
`resume_protocol`, `workspace_cwd`, `permission_mode`, `interactivity`,
`structured_output`, `system_prompt`, `mcp_servers`, `overlay`, and
`extra:<key>` for a provider-specific setting. The values of the system
prompt, the MCP servers, the overlay, and provider-specific settings are
never published; the other values are published with credentials masked.

Exact equality matches one code only, so `err.code == 'lifecycle/not-allowed'`
does not match any child. Test the type and subtype to handle the whole
family. Each `when` item is checked on its own, so a resume refusal below
runs both the family item and its exact item:

```yaml
failure:
    - when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"
      warn: "An action was refused where it was written: {{ err.detail.reason }}"
    - when: "err.code == 'lifecycle/not-allowed/resume'"
      warn: "The refreshed launch settings need a new session; use retry."
    - when: "err.code == 'lifecycle/not-allowed/resume-setting'"
      warn: "{{ err.detail.provider }} cannot resume with {{ err.detail.settings[0] }}; use retry."
    - when: "err.code == 'lifecycle/not-allowed/shell'"
      warn: "Move the shell action from initialize to start."
    - when: "err.code == 'lifecycle/not-allowed/shell-call'"
      warn: "Write the command as a shell mapping to read {{ err.detail.name }} when it runs."
```

Both resume children end the document's run in Claudine: its `failure` and
`finalize` read them, but a `retry` there does not run. Claudine's
composition docs show how the sequence that runs the document recovers
([Recovering from a refused resume](claudine/docs/topics/composition.md#recovering-from-a-refused-resume)).

Under `md` the event is `failed`. `md` never raises the resume children, and it
refuses a shell in `initialize` while parsing the document, before any
handler can run. A classification prefix (`ClassificationPrefix`) on
`lifecycle/not-allowed` still matches every child.

### Lifecycle grammar and action failures

Every other lifecycle code, and `loop/never-ends`, also names what went wrong
with a `detail.reason` token. A handler matches the token, never the message:

| Code | `detail.reason` tokens | Other facts in `err.detail` |
| --- | --- | --- |
| `lifecycle/conflict` | `say_conflict`, `multiple_flow_controls` | `property` |
| `lifecycle/unknown` | `unknown_field`, `unknown_verb`, `unknown_effect`, `host_not_identified` (DMLS) | `property`, `name`, `action`, `suggestion`, `expected`, `event`, `host` |
| `lifecycle/invalid-type` | `stack_invalid_shape`, `action_invalid_long_form`, `object_data_positional`, `object_data_parameter`, `set_not_mapping`, `with_not_mapping`, `invalid_property`, `empty_action` | `property`, `action`, `name`, `actual_type`, `rule`, `subject`, `parameters`, `count`, `maximum`, `accepted`, `description` |
| `lifecycle/invalid-value` | `invalid_property`, `empty_action`, `set_empty_key`, `set_dynamic_key`, `with_whole_mapping`, `with_dynamic_key`, `lifecycle_expression`, `evaluation_failed`, `with_evaluation_failed`, `cancellation_recovery`, `loop_invalid`, `rate_limit_policy_not_accepted`, `invalid_loop_action` | `property`, `name`, `expression`, `event`, `target`, `action`, `owner`, `iteration`, `action_index`, `total_actions`, `rule`, `actual_type`, `value_rule` (`shell_value_outside_set`, `not_a_number`, `not_a_whole_number`, `template_in_configuration`) with `value` and `found`; `description` only from `claudine`, for a loop or property rule it has not typed |
| `lifecycle/invalid-value/call-shape` | `call_shape` | `property`, `event` |
| `lifecycle/invalid-value/set-destination` | `set_destination` | `property`, `event`, `action` (`set`) |
| `lifecycle/invalid-value/duration` | `malformed`, `non_positive`, `out_of_range` | `property` (the authored path, such as `failure[0].resume.delay`), `event`; for `malformed`, `duration_fault` (`empty`, `no_number`, `missing_unit`, `invalid_number`, `unknown_unit`) and, for `unknown_unit`, the `unit` as written |
| `lifecycle/removed` | `removed_grammar`, `set_positional_removed`, `renamed_event` | `property`, `name`, `rule`, `action`, `replacement` |
| `lifecycle/failed` | `authored_error`, `action_failed`, `prep_failed`, `edit_failed`, `proxy_bootstrap_failed`, `initialize_failed`, `loop_gate_failed`, `requeue_failed` | `property`, `action`, `target`, `edit_failure`, `editor`, `iteration`, `event`, `authored_message`; for `prep_failed` whose target ended with a non-zero status and raised no error, `exit_code`; for `action_failed` with no classified cause, `action_failure` (`command_not_approved`, `command_unresolved`, `interrupted`, `cancelled_before_edit`, `cancelled_during_edit`, `no_local_target`, `recursive_unmatched`, `blank_path`, `path_type`, `missing_argument`, `unknown_effect`, `not_side_effect`, `no_recovery`, `output_write`, `output_open`, `file_reference`, `reserved_key`, `declaration_key`, `child_failed`, `cleanup_failed`, `operating_system`) with `command`, `reference`, `actual_type`, `name`, `declaration`, or `os_error`; a `file_reference` also sends `failure` (the resolver's class, such as `invalid-reference`), `reference_failure` (the rule, such as `relative_tree_escape` or `unsupported_scheme`), and `variable` or `scheme` where the rule has one |
| `loop/never-ends` | `loop_limit_exceeded` | `limit`, `iteration` |

`lifecycle/invalid-value/duration` is the `delay` of a `retry` or `resume`
that is not a positive duration a clock can count. The grammar is a number,
optional spaces, and a unit of seconds (`s`, `sec`, `second`, `seconds`),
minutes (`m`, `min`, `minute`, `minutes`), or hours (`h`, `hr`, `hour`,
`hours`), so `"2m"` and `"2 min"` are accepted and `"2 mins"` is
`malformed` with `duration_fault: unknown_unit` and `unit: mins`; `"0s"` is
`non_positive`, and `"-5s"` is `malformed` (`no_number`). A literal fails
while the host prepares the document; a computed value fails when its
handler evaluates. Either way the recovery does not run and spends no
attempt. A `delay` of the wrong type, or an unknown `backoff`, keeps its
ordinary parameter check:

```yaml
failure:
    - when: "err.code == 'lifecycle/invalid-value/duration' && err.detail.duration_fault == 'unknown_unit'"
      warn: "{{ err.detail.property }} uses the unit {{ err.detail.unit }}; write s, min, or h."
```

An action written as a call, such as `- info('done')`, is checked before the
document runs. A call that is a valid expression but not one action call
(`info('a') + 1`) is `lifecycle/invalid-value/call-shape`; a `set` call whose
first argument is not a quoted property name (`set(key, 1)`) is
`lifecycle/invalid-value/set-destination`. Text that does not parse keeps
`expression/malformed` (`reason: parse`), and a call with missing, surplus, or
mistyped arguments keeps `expression/arguments/missing`, `too-many`,
`invalid-type`, or `ambiguous`. On those expression codes, a lifecycle call
also sends the `event` that holds it, and `too-many` sends `mapping_options`
when the action takes options only its mapping form can pass: `proxy('./a.md',
1)` sends `mapping_options: [with]`, and `merge_frontmatter(spec, 5)` in
`initialize` sends `event: initialize`. A call inside an action's arguments,
such as `min` in `info(min('pear', 5))`, is an ordinary expression call and,
like an expression outside a lifecycle action, sends neither. Each is located at the action's property, with a caret on the
offending argument or insertion point when the authored text proves it.

These refusals are found while the document is prepared, before any of its
events runs, so validation or preparation reports them and the document's
own handlers never see them. Where a handler does receive one, it matches
the code and reads the typed detail:

```yaml
failure:
    - when: "err.code == 'lifecycle/invalid-value/call-shape'"
      warn: "{{ err.detail.property }} is not one action call."
    - when: "err.code == 'lifecycle/invalid-value/set-destination'"
      warn: "Write the property name in {{ err.detail.property }} as a quoted string."
    - when: "err.code == 'expression/arguments/too-many' && err.detail.mapping_options"
      warn: "Use the mapping form to pass {{ err.detail.mapping_options[0] }}."
```

Some tokens carry quoted text beside them. `authored_message` is the text an
`error` action gave; a reasonless `error` has none. An `authored_error` also
names the `event` whose stack raised it, as the host spells it (`composed` in
`md`, `start` in Claudine), except during cancellation cleanup, where no
single event owns the stack.

A grammar refusal sends the rule it breaks as `rule`, never a sentence: a
shape problem (`stack_type`, `action_type`, `branch_empty`, `arity`, …) with
the operands `subject`, `parameters`, `actual_type`, `count`, `maximum`, and
`accepted` (the signatures an action takes); a removed spelling (`stack`,
`action_verb`, `say_first`, `route`, …) with the `action` it named. On
`lifecycle/removed`, `replacement` is sent only for a renamed event or a
retired name and holds the new name.

Claudine's own grammars follow the same rule. A refused `loop:` sends a
`loop_*` rule (`loop_condition_missing`, `loop_max_zero`,
`loop_action_arity`, …) with `subject`, `value`, `actual_type`, `count`,
`expected_count`, `suggestion`, or `allowed`. A refused sequence sends, beside
its `reason`, the `rule` of the sequence grammar it breaks
(`group_tasks_empty`, `step_type`, `loop_on_leaf_task`, `kind_mismatch`, …)
with `subject`, `item`, `actual_type`, `value`, `other`, or `allowed`. A
configuration or policy check sends its `rule` (`messenger_active_unknown`,
`command_not_on_path`, `policy_path_unavailable`, …) with `name`, `value`,
and `provider`:

```yaml
failure:
    - when: "err.code == 'sequence/invalid-type' && err.detail.rule == 'group_tasks_empty'"
      warn: "the group {{ err.detail.group }} has no tasks"
```

```yaml
failure:
    - when: "err.code == 'lifecycle/invalid-type' && err.detail.rule == 'stack_type'"
      warn: "{{ err.detail.property }} must be a list of actions, not a {{ err.detail.actual_type }}"
```

A failed action never sends the failing code's own sentence. When the cause
is proven it is `action_failure` with its operands: a side effect given a file
reference it cannot use sends `file_reference` with the `reference` and the
`reference_failure` rule, and a `set` of a name the program owns sends
`reserved_key` with the `name`. A failure that has a classified cause, such
as a failed `edit` or a failed `prep` target, keeps it as `err.cause` instead
of copying its message; an `edit` refused before anything ran names why in
`edit_failure` (for example `occupied` or `stdout_not_terminal`). An action
failure with neither names only its `action`:

```yaml
failure:
    - when: "err.detail.action_failure == 'file_reference' && err.detail.reference_failure == 'relative_tree_escape'"
      warn: "{{ err.detail.reference }} points outside the project"
    - when: "err.detail.action_failure == 'reserved_key'"
      warn: "rename the property {{ err.detail.name }}"
```

```yaml
failure:
    - when: "err.code == 'lifecycle/failed' && err.detail.reason == 'authored_error'"
      warn: "Stopped on purpose: {{ err.detail.authored_message }}"
    - when: "err.code == 'lifecycle/failed' && err.detail.reason == 'edit_failed'"
      warn: "Could not edit {{ err.detail.target }}: {{ err.cause.message }}"
    - when: "err.code == 'loop/never-ends'"
      warn: "The loop stopped after {{ err.detail.iteration }} of {{ err.detail.limit }} passes."
```

`md` reads unknown and other hosts' actions as inert, so it raises
`unknown_verb` only where a host parses its actions strictly.

### Supporting context added by a host

A classified entry says only what its template writes. A Darkmatter
finding's `hint`, its notes (`Diagnostic::with_note`), and its display notes
(`Diagnostic::with_display_note`) stay on the finding for reports that print
an unclassified record; they never reach `err.detail`, the event's message,
or its log entry. To tell the reader something more, add a typed fact and
write the sentence in the template:

```yaml
# Not this: a note the entry will not show.
#   diagnostic.with_note("the value came from --set")
# This: a fact the template turns into words.
detail: {reason: type_mismatch, property: /count, via: caller}
```

```markdown
::block when="err.detail.via == 'caller'"
The value comes from the caller, not from the document.
::end-block
```

Context that is not a sentence still travels as data: the enclosing calls in
`trail`, and other sites in `related`, whose `note` is a neutral label such
as "previous declaration", never an explanation or a remedy.

Enclosing placement retains the producer's supporting `related` locations
and appends newly proven sites without duplication. For example, a failed
`prep` target keeps the child's `agent` setting location while its task
frame identifies the parent's call. Repeated placement preserves the same
finished entry when nothing changes.

When a list declaration fails because of a referenced schema, its event uses
the typed schema cause's reason and preserves the reference in both
`detail.reference` and the finished message. A reason such as `unresolved`
alone cannot tell an author which schema needs correction.

A host that has additional typed facts for fields admitted by the selected
message template can use `EventOccurrence::with_detail_fields`. It preserves
observation, immediate cause, evidence and the shared delivery claim, and
prepares the changed view once on its first read. Enclosing calls usually
belong in `trail` and display evidence instead: adding an undeclared detail
field makes template validation fail. A collected parameter verdict uses
`document_schema::validation_problems` to keep every remaining problem while
the first typed problem selects the classification and primary property.

Claudine's launch failures declare separate `interactive_origin`,
`timeout_origin`, and `provider_origin` fields where applicable. An origin
either identifies the authored key with `file`, `key`, `line`, and `column`,
or names a caller or environment `supplier`. For an invalid forwarded option,
`detail.argument` contains its redacted spelling and `detail.failure` gives
the mismatch kind. A `parameters/missing` or `parameters/invalid-value`
failure that a provider reported can retain the provider's redacted line as
`detail.native_line` even when presentation already showed that line. The
`agent/*`, `session/*`, and `system/*` codes have no `native_line`: the
provider's words are `detail.provider_message`, and `detail.line_shown` says
that its output already showed them. A
completion failure lists its property findings as `detail.problems` with a
typed `property`, `kind`, and `reason` per item.

When an unresolved reference retains the resolver's probe, `detail.resolution`
records the authored and effective reference kinds, the available directory
anchors, and the ordered candidate paths with their provenance and outcome.

When two or more validation problems contribute to a verdict,
`detail.validation_problems` lists them in validator order after the host
removes duplicates already reported elsewhere. Each item gives its own
`code`, JSON Pointer `property`, and a `reason` token naming the kind of
problem: `missing_required`, `type_mismatch`, `constraint_violation`,
`kind_check`, `unknown_key`, `near_miss_key`, `removed_key`,
`invalid_file_reference`, or `default_preparation_failed`. Read `schema_path`
and fields such as `minimum`, `pattern`, `missing_key`, `suggestions`, or
`replacement` when the validator established them. A refusal by one of
SimplifiedSchema's own keywords is `keyword`, with its `rule` (or `grammar`)
and operands. Where no typed field fits, `validator_message` quotes the
`jsonschema` validator's own wording. An item has no
`hint` or `message`: the template writes one sentence per item from these
facts. `location`
points to the item's own source. When established, `via` identifies the
supply operation and `origin` identifies who supplied the value. A
caller-supplied value has no authored line in the document. Where the report
prints one row per problem, the first row carries the ordered list and is
the same occurrence the failure handler receives.

For a report that lists a type mismatch in `count` and then a minimum
violation in `limit`, this Claudine handler reads the secondary problem.

```yaml
failure:
        - when: "err.code == 'parameters/invalid-type' && err.detail.validation_problems != null && err.detail.validation_problems[1].property == '/limit' && err.detail.validation_problems[1].minimum == 1"
          warn: "Set limit to 1 or greater."
```

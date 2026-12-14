//! Every place in the `claudine` library that gives a diagnostic an authored line either
//! retains its captured site or is listed here with the reason it does not.
//! The engine, its rules, and its limits are documented in
//! `darkmatter/cli/tests/common/located_diagnostic_guard.rs`.

#[allow(clippy::duplicate_mod)]
#[path = "../../../../darkmatter/cli/tests/common/located_diagnostic_guard.rs"]
mod engine;

use engine::Entry;

const ATTACH: &str = "composition/error/user_events.rs";
const FAILURE: &str = "composition/report_diagnostics/failure.rs";
const PREFLIGHT: &str = "composition/preflight.rs";
const BINDINGS: &str = "composition/lifecycle/bindings.rs";

const ENTRIES: &[Entry] = &[
    captures(
        ATTACH,
        "CompositionError::attach_classified",
        1,
        "a refused command whose opener discovery proved sets the record's excerpt from that authored span",
    ),
    captures(
        ATTACH,
        "CompositionError::attach_classified",
        1,
        "one construction serves every empty body: a cause's authored excerpt is attached, and an inline prompt written in frontmatter carries its position and no text, so that arm attaches none",
    ),
    no_site(
        ATTACH,
        "CompositionError::attach_classified",
        1,
        "a refused command whose opener was not proved carries its file and a line number and no authored span to cut",
    ),
    captures(
        ATTACH,
        "CompositionError::required_property_record",
        1,
        "a required-property warning takes its line from the declaration site its enriched excerpt captured, and that site is the record's capture",
    ),
    no_site(
        ATTACH,
        "CompositionError::attach_classified",
        1,
        "a rejected agent edit's line counts the agent's edited document, whose text the rejection does not carry",
    ),
    no_site(
        ATTACH,
        "CompositionError::attach_classified",
        1,
        "a schema problem's line is read from the retained frontmatter and published as that problem's row location in the aggregate's `validation_problems` detail, which carries no text; `failure_diagnostics` attaches the site to each record it lifts",
    ),
    // The refusals that carry their origins as related rows.
    no_site(
        ATTACH,
        "CompositionError::attach_classified",
        1,
        "the document key that supplied a refused launch setting is a `SettingOrigin::Document` (file, key, line, column, no text), published as a related row; the `session/conflict`, `agent/unsupported`, and `agent/missing` templates place no source",
    ),
    captures(FAILURE, "failure_diagnostics", 1, "the line a record is lifted to sets its excerpt and captured site from the retained frontmatter"),
    captures(
        FAILURE,
        "project_failure_diagnostics",
        1,
        "a blacklisted command whose opener discovery proved takes the excerpt of that authored span",
    ),
    no_site(
        FAILURE,
        "project_failure_diagnostics",
        1,
        "a blacklisted command whose opener was not proved carries its file and a line number; only an excerpt the caller's context proved is attached",
    ),
    captures(
        FAILURE,
        "typed_failure_diagnostic",
        1,
        "the carried `SequenceSite` position takes the caller's excerpt, else the line the raising layer cut into the site",
    ),
    no_site(
        FAILURE,
        "typed_failure_diagnostic",
        1,
        "a sequence error's related site is published as the position of a `referenced here` related row, which carries no text",
    ),
    captures(
        "composition/report_diagnostics/warning.rs",
        "authored_value_sites",
        1,
        "each dropped property's excerpt retains its whole captured property from the already-loaded source",
    ),
    no_site(
        "composition/schema/findings.rs",
        "TriggerFindings::record",
        1,
        "an invalid-trigger finding carries the trigger file's path and a position; the trigger's text is not held with it",
    ),
    no_site(
        "diagnostics/user_events.rs",
        "from_config_problem",
        1,
        "a `ConfigProblem` holds its file, line, and column; the configuration text is not kept with it",
    ),
    captures(
        "diagnostics/user_events.rs",
        "from_harness_error",
        1,
        "a refused duration's captured site is published as the occurrence's primary source",
    ),
    // A nested sequence's source command.
    link_only(
        PREFLIGHT,
        "resolve_graph_shell_approvals",
        "command.source_file.clone(), CommandLocation::default()",
        "a graph command is recorded with its text and source file and no property identity, so approval is handed no origin and a refusal names the file alone",
    ),
    // A blacklisted lifecycle `shell` action, live.
    link_only(
        PREFLIGHT,
        "resolve_lifecycle_shell_approvals",
        "lifecycle_source_path.to_path_buf(), CommandLocation::default()",
        "a lifecycle command is audited from the parsed lifecycle; a `CommandLocation` holds only a document command origin, which a lifecycle command has none of, so a refusal names the file alone",
    ),
    // A blacklisted lifecycle `shell` action, in a dry run.
    link_only(
        PREFLIGHT,
        "lifecycle_blacklist_refusals",
        "source_path.to_path_buf(), CommandLocation::default()",
        "the dry run judges the prepared lifecycle's commands with the same origin-less location as the live audit, so each refusal names the file alone",
    ),
    // A `_loop_*` read: the one constructor, then its body and render-time callers.
    link_only(
        BINDINGS,
        "removed_loop_grammar",
        "site: None",
        "every retired `_loop_*` refusal is built from the file and an authored path string, with no site",
    ),
    link_only(
        BINDINGS,
        "reject_removed_loop_reads_in_document",
        "removed_loop_grammar(source_path, format!(",
        "a body read's line is computed from the held body and published only inside the refusal's `body:<line>` path; no position or site is built",
    ),
    link_only(
        BINDINGS,
        "removed_loop_read_in_composition",
        "removed_loop_grammar(source_path,",
        "a `_loop_*` read found while rendering is identified by the unavailable binding's root alone and reported at the path `render`; the failing span is not consulted",
    ),
    // A lifecycle verb error.
    link_only(
        "composition/error/user_events/lifecycle_facts.rs",
        "facts",
        "E::LifecycleUnknownVerb { source_path, property, verb, .. }",
        "`LifecycleUnknownVerb` carries its file, the action's authored path, and the verb, and no position or site, so the record names the file alone",
    ),
];

const fn captures(path: &'static str, item: &'static str, count: usize, how: &'static str) -> Entry {
    Entry::Captures { path, item, count, how }
}

const fn no_site(path: &'static str, item: &'static str, count: usize, reason: &'static str) -> Entry {
    Entry::NoSite { path, item, count, reason }
}

const fn link_only(path: &'static str, item: &'static str, anchor: &'static str, reason: &'static str) -> Entry {
    Entry::LinkOnly { path, item, anchor, reason }
}

#[test]
fn every_located_diagnostic_retains_its_site_or_is_a_named_exception() {
    // Spelled for CI's test-input index, which does not count the `#[path]`
    // include above (`source-inputs` in Cargo.toml).
    let _ = include_str!("../../../../darkmatter/cli/tests/common/located_diagnostic_guard.rs");
    let _ = include_str!("../../../../darkmatter/cli/tests/common/source_scan.rs");
    engine::assert_accounted(&biscuit_test_harness::manifest_dir!().join("src"), ENTRIES);
}

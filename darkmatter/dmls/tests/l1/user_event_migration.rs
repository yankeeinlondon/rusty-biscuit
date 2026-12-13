//! F2/L1: DMLS's code table participates in the same exact selector migration.

#[test]
fn editor_codes_have_exact_replacements_and_no_table_entry_is_unchecked() {
    use dmls::diagnostics::codes::code;
    let source = include_str!("../../src/diagnostics/codes.rs");
    let declarations = source.split_once("pub mod code {").unwrap().1.lines()
        .filter(|line| line.trim_start().starts_with("pub const ")).count();
    let codes = [
        code::BROKEN_PATH,
        code::CONTEXT_BUILD_FAILURE,
        code::MISSING_ANCHOR,
        code::DUPLICATE_HEADING,
        code::WIKI_UNRESOLVED_TARGET,
        code::WIKI_AMBIGUOUS_TARGET,
        code::WIKI_HEADING_MISSING,
        code::WIKI_EMPTY_TARGET,
        code::WIKI_EMPTY_HEADING,
        code::WIKI_UNSUPPORTED_SYNTAX,
        code::WIKI_PORTABILITY_COLLISION,
        code::WIKI_INVALID_PERCENT_ESCAPE,
        code::WIKI_CONFUSING_EXTENSION,
        code::WIKI_HEADING_SPELLING,
        code::WIKI_AMBIGUOUS_AFTER_RENAME,
        code::FM_YAML_PARSE,
        code::SCHEMA_INVALID_SHAPE,
        code::SCHEMA_INVALID_TYPE_DEFINITION,
        code::SCHEMA_PREPARE,
        code::HOST_TRIGGER_CONFLICT,
        code::SCHEMA_TYPE_MISMATCH,
        code::SCHEMA_CONSTRAINT,
        code::SCHEMA_KIND_CHECK,
        code::SCHEMA_MISSING_REQUIRED,
        code::SCHEMA_UNKNOWN_KEY,
        code::SCHEMA_REMOVED_KEY,
        code::SCHEMA_NEAR_MISS_KEY,
        code::SCHEMA_INVALID_FILE_REFERENCE,
        code::SCHEMA_INVALID_SUGGESTION,
        code::LIFECYCLE_UNKNOWN_HOST,
        code::LIFECYCLE_INVALID_DELAY,
        code::LIFECYCLE_CALL,
        code::SCHEMA_DOCUMENT_MALFORMED,
        code::STYLE_UNKNOWN_KEY,
        code::STYLE_DEPRECATED_KEY,
        code::DIRECTIVE_UNKNOWN,
        code::DIRECTIVE_UNCLOSED_BLOCK,
        code::DIRECTIVE_UNMATCHED_END,
        code::DIRECTIVE_MALFORMED_OPTION,
        code::DIRECTIVE_INVALID_OPTION_VALUE,
        code::DIRECTIVE_MALFORMED_DISCLOSURE,
        code::TRANSCLUSION_BROKEN_PATH,
        code::TRANSCLUSION_NULLABLE_TARGET,
        code::TRANSCLUSION_CYCLE,
        code::EXPRESSION_MALFORMED,
        code::EXPRESSION_UNDECLARED_PROPERTY,
        code::EXPRESSION_UNKNOWN_FUNCTION,
        code::EXPRESSION_UNDECLARED_MEMBER,
        code::EXPRESSION_UNKNOWN_CURRENT_MEMBER,
        code::EXPRESSION_UNAVAILABLE_GLOBAL,
        code::EXPRESSION_UNKNOWN_ERROR_CODE,
        code::EXPRESSION_NESTED_SPAN_IN_LITERAL,
        code::EXPRESSION_INCOMPATIBLE_CALL,
        code::EXPRESSION_UNCERTAIN_CALL,
        code::EXPRESSION_ALWAYS_FALSE_CALL,
        code::EXPRESSION_INCOMPLETE_ANALYSIS,
        code::COLLECTION_MALFORMED,
        code::COLLECTION_UNTYPED_MAP_SOURCE,
        code::COLLECTION_UNTYPED_FILTER_SOURCE,
        code::COLLECTION_INVALID_SOURCE,
        code::EXPRESSION_INVALID_CALLBACK,
        code::EXPRESSION_INVALID_SPREAD_OPERAND,
        code::COLLECTION_PATTERN_MISMATCH,
        code::COLLECTION_INVALID_SORT_KEY,
        code::FENCE_UNKNOWN_LANGUAGE,
        code::SECURITY_DISALLOWED_COMMAND,
        code::SHELL_INVALID_SUFFIX,
    ];
    assert_eq!(codes.len(), declarations, "add each new editor code to this migration guard");
    for code in codes {
        assert!(darkmatter::user_events::migration::replacement(code).is_some(), "unmapped editor code: {code}");
    }
}

#[test]
fn editor_bookkeeping_and_typed_projection_crosswalk_match_live_routes() {
    use darkmatter::user_events::migration::replacement;
    for code in ["dm.expression.unavailable_global", "dm.expression.nested_span_in_literal"] {
        assert_eq!(replacement(code).unwrap().classifications, &["expression/not-allowed"]);
    }
    for code in ["dm.expression.unknown_current_member", "composition.unknown_current_member"] {
        assert_eq!(replacement(code).unwrap().classifications, &["expression/unknown"]);
    }
    assert!(replacement("dm.schema.invalid_type_definition").unwrap().classifications.contains(&"schema/missing-file"));
    assert!(crate::common::matches_event_prefix("sequence/missing", "composition.no_executable"));
    assert!(crate::common::matches_event_prefix("composition.no_executable", "composition.no_executable"));
    assert!(!crate::common::matches_event_prefix("sequence/conflict", "composition.no_executable"));
    for code in ["dm.schema.slot_pending", "dm.expression.incomplete_analysis"] {
        let entry = replacement(code).unwrap();
        assert!(entry.classifications.is_empty() && entry.routine.is_some());
    }
}

//! Internal checker identities and public diagnostic source names.
//!
//! Classified publications replace these checker codes with the captured event's
//! active classification. The internal identities still select the exact typed
//! checker and its quick fix when several checks share one classification.
//! Routine analysis notices without user events retain their original codes.

/// Namespaced diagnostic `source` values (LSP `Diagnostic.source`).
pub mod source {
    /// CommonMark/GFM structural problems.
    pub const MARKDOWN: &str = "darkmatter.markdown";
    /// Link, anchor, and reference resolution problems.
    pub const LINKS: &str = "darkmatter.links";
    /// Wiki-link (`[[…]]`) resolution problems (R-8).
    pub const WIKI: &str = "darkmatter.wiki";
    /// Frontmatter (YAML) problems.
    pub const FRONTMATTER: &str = "darkmatter.frontmatter";
    /// Schema validation problems.
    pub const SCHEMA: &str = "darkmatter.schema";
    /// Compose-pipeline problems.
    pub const COMPOSE: &str = "darkmatter.compose";
    /// `style:` frontmatter problems.
    pub const STYLE: &str = "darkmatter.style";
    /// Shell-policy problems.
    pub const SECURITY: &str = "darkmatter.security";
    /// The document's file-resolution context could not be built.
    pub const CONTEXT: &str = "darkmatter.context";
}

/// Checker identities before classified publication.
pub mod code {
    /// A relative link path matched no indexed document.
    pub const BROKEN_PATH: &str = "dm.links.broken_path";
    /// The document has no file-resolution context, so no file reference in
    /// it is resolved. Reported once, at the top of the document.
    pub const CONTEXT_BUILD_FAILURE: &str = "dm.context.build_failure";
    /// A link resolved to a document but the `#fragment`/anchor was missing.
    pub const MISSING_ANCHOR: &str = "dm.links.missing_anchor";
    /// Two or more headings generate the same GitHub anchor slug.
    pub const DUPLICATE_HEADING: &str = "dm.links.duplicate_heading";

    /// A wiki file target matched no document.
    pub const WIKI_UNRESOLVED_TARGET: &str = "wiki.unresolved-target";
    /// A wiki file target matched multiple documents.
    pub const WIKI_AMBIGUOUS_TARGET: &str = "wiki.ambiguous-target";
    /// A wiki file resolved but its `#heading` fragment did not.
    pub const WIKI_HEADING_MISSING: &str = "wiki.heading-missing-in-target";
    /// An empty wiki target (`[[]]` / `[[|alias]]`).
    pub const WIKI_EMPTY_TARGET: &str = "wiki.empty-target";
    /// An empty wiki heading query (`[[target#]]`).
    pub const WIKI_EMPTY_HEADING: &str = "wiki.empty-heading";
    /// A v1-unsupported wiki form (embed, block ref, interwiki).
    pub const WIKI_UNSUPPORTED_SYNTAX: &str = "wiki.unsupported-syntax";
    /// Indexed paths collide under case-fold/NFC normalization.
    pub const WIKI_PORTABILITY_COLLISION: &str = "wiki.portability-collision";
    /// A malformed percent escape in a wiki target, treated literally.
    pub const WIKI_INVALID_PERCENT_ESCAPE: &str = "wiki.invalid-percent-escape";
    /// A wiki target resolved to a file whose name is visually confusing
    /// (`note.md.md`).
    pub const WIKI_CONFUSING_EXTENSION: &str = "wiki.confusing-extension";
    /// A wiki heading resolved by exact text but a different heading would
    /// match by slug.
    pub const WIKI_HEADING_SPELLING: &str = "wiki.ambiguous-heading-spelling";
    /// A rename would leave a wiki link with no unique replacement spelling
    /// (R-8 file-rename rule 11).
    pub const WIKI_AMBIGUOUS_AFTER_RENAME: &str = "wiki.ambiguous-after-rename";

    // ── Frontmatter / schema (R-5, source `darkmatter.frontmatter` /
    // `darkmatter.schema`) ──

    /// The frontmatter YAML could not be parsed.
    pub const FM_YAML_PARSE: &str = darkmatter::markdown::compose::report_diagnostics::FRONTMATTER_PARSE_CODE;
    /// The `$schema` value is not a valid schema shape.
    pub const SCHEMA_INVALID_SHAPE: &str = "dm.schema.invalid_schema_shape";
    /// A semantic `type-definition` value does not parse as one property
    /// definition, or a named-type reference or composition operand does not
    /// resolve to a usable definition (unknown name, conflict, cycle, a
    /// composed target that is no object or cannot be looked up).
    pub const SCHEMA_INVALID_TYPE_DEFINITION: &str = "dm.schema.invalid_type_definition";
    /// The schema could not be resolved, merged, or compiled.
    pub const SCHEMA_PREPARE: &str = simplified_schema::SCHEMA_PREPARE_CODE;
    /// Two matched triggers of the document's registered host declare a
    /// property or the root rules incompatibly, so the host layer cannot be
    /// built.
    pub const HOST_TRIGGER_CONFLICT: &str = darkmatter::config::registration::merge::HOST_TRIGGER_CONFLICT_CODE;
    /// A value did not match its declared type.
    pub const SCHEMA_TYPE_MISMATCH: &str = simplified_schema::SCHEMA_TYPE_MISMATCH_CODE;
    /// A non-type constraint (range, length, pattern, enum, …) failed.
    pub const SCHEMA_CONSTRAINT: &str = simplified_schema::SCHEMA_CONSTRAINT_CODE;
    /// A YAML document of one of Darkmatter's kinds fails a check its
    /// definition cannot state (an invalid trigger `$path` glob).
    pub const SCHEMA_KIND_CHECK: &str = simplified_schema::SCHEMA_KIND_CHECK_CODE;
    /// A required key is absent.
    pub const SCHEMA_MISSING_REQUIRED: &str = simplified_schema::SCHEMA_MISSING_REQUIRED_CODE;
    /// A key the schema does not declare is present (strict mode).
    pub const SCHEMA_UNKNOWN_KEY: &str = simplified_schema::SCHEMA_UNKNOWN_KEY_CODE;
    /// A key the schema declares `removed(<replacement>)` is present; the
    /// replacement is the diagnostic's hint.
    pub const SCHEMA_REMOVED_KEY: &str = simplified_schema::SCHEMA_REMOVED_KEY_CODE;
    /// Advice: an undeclared key of an opted-in open object closely
    /// resembles one declared key.
    pub const SCHEMA_NEAR_MISS_KEY: &str = simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE;
    /// A `file(...)`-typed value failed to parse, resolve, or match a file.
    pub const SCHEMA_INVALID_FILE_REFERENCE: &str = simplified_schema::SCHEMA_INVALID_FILE_REFERENCE_CODE;
    /// A `suggest(...)` candidate is invalid metadata: it fails its target
    /// schema's type, range, integer, length, not-empty, or pattern constraint,
    /// or uses invalid decimal syntax or an unsupported lossless representation.
    pub const SCHEMA_INVALID_SUGGESTION: &str = "dm.schema.invalid_suggestion";
    /// A root key is a host-only lifecycle event of a registered host that
    /// does not identify the document, so it is data here. Ranged at the key.
    pub const LIFECYCLE_UNKNOWN_HOST: &str = "dm.lifecycle.unknown_host";
    /// A `retry` or `resume` delay literal the duration grammar refuses.
    /// Ranged at the `delay` key.
    pub const LIFECYCLE_INVALID_DELAY: &str = darkmatter::markdown::compose::report_diagnostics::LIFECYCLE_FAILURE_CODE;
    /// A lifecycle action written as a call that the lifecycle parser
    /// refuses, or a `shell(…)` call reading a value command approval cannot
    /// see. Its registered code (`expression/malformed`,
    /// `lifecycle/invalid-value/call-shape`, `lifecycle/unknown`, …) is the
    /// attached event's. Ranged at the failure's span, else the scalar.
    pub const LIFECYCLE_CALL: &str = darkmatter::markdown::compose::report_diagnostics::LIFECYCLE_FAILURE_CODE;
    /// A recognized standalone SimplifiedSchema envelope is malformed (missing
    /// or non-mapping `types`, unsupported tagged-envelope keys, or an invalid
    /// payload).
    pub const SCHEMA_DOCUMENT_MALFORMED: &str = "dm.schema.document_malformed";

    /// A `style:` key the style schema does not recognize.
    pub const STYLE_UNKNOWN_KEY: &str = "dm.style.unknown_key";
    /// A deprecated `style:` key (a canonical replacement exists).
    pub const STYLE_DEPRECATED_KEY: &str = "dm.style.deprecated_key";

    // ── Layer-3 Darkmatter DSL overlay (source `darkmatter.compose` /
    // `darkmatter.security`) ──

    /// A `::` directive keyword the DSL does not recognize.
    pub const DIRECTIVE_UNKNOWN: &str = "dm.directive.unknown";
    /// A `::block` / `::shell-block` / disclosure triple left unclosed.
    pub const DIRECTIVE_UNCLOSED_BLOCK: &str = "dm.directive.unclosed_block";
    /// A `::end-block` closer with no matching opener.
    pub const DIRECTIVE_UNMATCHED_END: &str = "dm.directive.unmatched_end";
    /// An option key a directive family does not recognize.
    pub const DIRECTIVE_MALFORMED_OPTION: &str = "dm.directive.malformed_option";
    /// A recognized option whose value composition rejects (an
    /// `interpolate=` that is not a boolean word or unquoted `null`).
    pub const DIRECTIVE_INVALID_OPTION_VALUE: &str = "dm.directive.invalid_option_value";
    /// A `::disclosure` triple left structurally malformed.
    pub const DIRECTIVE_MALFORMED_DISCLOSURE: &str = "dm.directive.malformed_disclosure";
    /// A `::file`/`::code`/`::toc-linking` target that matched no file.
    pub const TRANSCLUSION_BROKEN_PATH: &str = "dm.transclusion.broken_path";
    /// A whole-value directive target that may evaluate to null at runtime.
    pub const TRANSCLUSION_NULLABLE_TARGET: &str = "dm.transclusion.nullable_target";
    /// A `::file`/`::code` transclusion cycle.
    pub const TRANSCLUSION_CYCLE: &str = "dm.transclusion.cycle";
    /// A malformed `{{ … }}` interpolation or `when=` expression.
    pub const EXPRESSION_MALFORMED: &str = "dm.expression.malformed";
    /// A bare expression root that is an undeclared document property: no
    /// frontmatter key, schema property, reserved namespace, or function.
    pub const EXPRESSION_UNDECLARED_PROPERTY: &str = "dm.expression.undeclared_property";
    /// A call to a function outside Darkmatter's closed function catalog.
    pub const EXPRESSION_UNKNOWN_FUNCTION: &str = darkmatter::markdown::compose::report_diagnostics::UNKNOWN_FUNCTION_CODE;
    /// A constant member read whose base has a known closed object type
    /// that does not declare the member.
    pub const EXPRESSION_UNDECLARED_MEMBER: &str = darkmatter::markdown::compose::expression::UNDECLARED_MEMBER_CODE;
    /// A dotted `current` read whose first member the selected host's
    /// catalog does not have. The code is Darkmatter's.
    pub const EXPRESSION_UNKNOWN_CURRENT_MEMBER: &str =
        darkmatter::markdown::compose::expression::UNKNOWN_CURRENT_MEMBER_CODE;
    /// A read, inside a lifecycle stack, of a global the event's binding view
    /// declares unavailable (`err` outside an error event).
    pub const EXPRESSION_UNAVAILABLE_GLOBAL: &str = "dm.expression.unavailable_global";
    /// A string compared with `err.code`, inside a lifecycle stack of a host
    /// whose lifecycle artifact publishes its error codes, that is none of
    /// them. Its attached event is `expression/unknown`, with
    /// `detail.what: error-code`; classified publication uses that event code.
    pub const EXPRESSION_UNKNOWN_ERROR_CODE: &str = "dm.expression.unknown_error_code";
    /// A `{{ … }}` span inside a quoted string literal on a single-pass
    /// lifecycle surface, where it is never interpolated.
    pub const EXPRESSION_NESTED_SPAN_IN_LITERAL: &str = "dm.expression.nested_span_in_literal";
    /// A function call Darkmatter's design-time check proves wrong (argument
    /// category 5, a wrong argument count, or an ambiguous overload), so
    /// composition rejects the document. Ranges the argument, or the whole
    /// call for a call-level problem. The code is Darkmatter's.
    pub const EXPRESSION_INCOMPATIBLE_CALL: &str = darkmatter::markdown::compose::expression::INCOMPATIBLE_CALL_CODE;
    /// A call argument that might not bind: category 3, and with
    /// `expressions.strict` also categories 2 and 4. The code is
    /// Darkmatter's, which composition reports under too.
    pub const EXPRESSION_UNCERTAIN_CALL: &str = darkmatter::markdown::compose::expression::UNCERTAIN_CALL_CODE;
    /// A call that is always `false`: an authored literal argument is not a
    /// well-formed file reference. The code is Darkmatter's, which
    /// composition reports under too.
    pub const EXPRESSION_ALWAYS_FALSE_CALL: &str = darkmatter::markdown::compose::expression::ALWAYS_FALSE_CALL_CODE;
    /// A call to a host function whose facts artifact is missing, stale, or
    /// invalid: no argument category or narrowing is known for it. The code
    /// is Darkmatter's.
    pub const EXPRESSION_INCOMPLETE_ANALYSIS: &str =
        darkmatter::markdown::compose::expression::INCOMPLETE_ANALYSIS_CODE;
    /// A malformed `::map` / `::filter` region, header, or option. The code
    /// is Darkmatter's (`collection_blocks::diagnostics`), as are the
    /// collection codes below; composition reports under the same ones.
    pub const COLLECTION_MALFORMED: &str = darkmatter::markdown::compose::collection_blocks::diagnostics::MALFORMED_CODE;
    /// A `::map` source with no iterable declaration (a warning when the
    /// untyped-source recovery is allowed).
    pub const COLLECTION_UNTYPED_MAP_SOURCE: &str =
        darkmatter::markdown::compose::collection_blocks::diagnostics::UNTYPED_MAP_SOURCE_CODE;
    /// A `::filter` source with no iterable declaration (a warning when the
    /// untyped-source recovery is allowed).
    pub const COLLECTION_UNTYPED_FILTER_SOURCE: &str =
        darkmatter::markdown::compose::collection_blocks::diagnostics::UNTYPED_FILTER_SOURCE_CODE;
    /// A source known not to be iterable.
    pub const COLLECTION_INVALID_SOURCE: &str =
        darkmatter::markdown::compose::collection_blocks::diagnostics::INVALID_SOURCE_CODE;
    /// A callback that does not parse or binds a protected name.
    pub const EXPRESSION_INVALID_CALLBACK: &str =
        darkmatter::markdown::compose::collection_blocks::diagnostics::INVALID_CALLBACK_CODE;
    /// An object spread whose operand is provably neither an object nor
    /// `null`, ranged at the operand. The code is Darkmatter's, which
    /// composition reports under too.
    pub const EXPRESSION_INVALID_SPREAD_OPERAND: &str =
        darkmatter::markdown::compose::expression::INVALID_SPREAD_OPERAND_CODE;
    /// A pattern that cannot bind its input or result.
    pub const COLLECTION_PATTERN_MISMATCH: &str =
        darkmatter::markdown::compose::collection_blocks::diagnostics::PATTERN_MISMATCH_CODE;
    /// A `sort=` key that is provably not a number or a string.
    pub const COLLECTION_INVALID_SORT_KEY: &str =
        darkmatter::markdown::compose::collection_blocks::diagnostics::INVALID_SORT_KEY_CODE;
    /// A fenced-code info string whose language token no grammar recognizes.
    pub const FENCE_UNKNOWN_LANGUAGE: &str = "dm.fence.unknown_language";
    /// A `::shell` / `::shell-block` / `$()` command the shell policy disallows.
    pub const SECURITY_DISALLOWED_COMMAND: &str = "dm.security.disallowed_command";
    /// A frontmatter `$()` suffix that is unrecognized, empty, repeated, a
    /// second result suffix, or followed by non-suffix text.
    pub const SHELL_INVALID_SUFFIX: &str = "dm.shell.invalid_suffix";
}

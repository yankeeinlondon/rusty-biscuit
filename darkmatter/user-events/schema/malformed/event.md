---
title: 'Malformed Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    validation_problems[].code: lifecycle
    validation_problems[].origin: lifecycle
    validation_problems[].schema_path: report
    validation_problems[].location.file: report
    validation_problems[].location.line: report
    validation_problems[].location.column: report
    validation_problems[].location.section: report
    validation_problems[].arm_index: report
    validation_problems[].union_rules[].arm: report
    validation_problems[].union_rules[].kind: report
    validation_problems[].union_rules[].expected_type: report
    validation_problems[].union_rules[].minimum: report
    validation_problems[].union_rules[].pattern: report
    validation_problems[].schema_default.path: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(grammar, convert, slot_inadmissible, slot_pattern_rejected, slot_not_a_type, slot_nested, slot_reachable, slot_local_reference, slot_invalid_expansion, slot_result, not_a_schema_document, unsupported_json_dialect, invalid_json_schema, schema_document, callable_catalog, baseline, build_validator, frontmatter_shape, invalid_composition_target, invalid_example, trigger_match, kind_reserved, kind_unavailable, trigger_renamed, trigger_envelope_yaml, trigger_vacuous_match, embedded_bundle, trigger_payload_not_mergeable, trigger_payload_compile, invalid_default, invalid_template, missing_simplified_envelope, invalid_suggestion, baseline_yaml, schema_parse, sequence_state_schema, default_preparation_failed; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        reference: string -> the reference as written
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        expression: string -> the slot expression as written
        schema_path: string -> the JSON Pointer of the failing keyword in the lowered schema
        field: string -> the place in the trigger, written from `match` down
        value: string -> the rejected value as written
        suggestion: string -> the spelling to use instead
        cause: enum(types_only, no_schema_property, not_a_mapping, json_missing_dialect, selected_by_kind, namespace_catalog, callable_catalog, trigger_envelope, root_union_import, reference_import, function_type) -> why the file is not a schema here, or why a declaration cannot become a JSON Schema
        parser_message: string -> the parser's own words, quoted
        validator_message: string -> the JSON Schema validator's own words, quoted
        via: string -> the operation that judged the value
        importer: string -> the registered bundle member that imports the failing library
        certain: boolean -> whether the failure is proven rather than inferred
        validation_problems: >-
            { code: string(required), reason: enum(missing_required, type_mismatch, constraint_violation, kind_check, unknown_key, near_miss_key, removed_key, invalid_file_reference, default_preparation_failed; required),
            property: string(required), via: string, origin: enum(author, caller, provider, environment, internal),
            schema_path: string, location: { file: string(required), line: number, column: number, section: string },
            arm_index: number, description: string, validator_message: string, replacement: string,
            offending_properties: string[], suggestions: string[], reference: string, failure: string,
            minimum_items: number, minimum: number, pattern: string, missing_key: string, union_type_mismatch: boolean,
            union_rules: { arm: number(required), kind: enum(type, minimum, pattern; required),
            expected_type: string, minimum: number, pattern: string }[],
            schema_default: { path: string(required), schema_location: string(required), schema_file: string } }[]
            -> every problem the schema check found, in order, when it found more than one
example:
    code: schema/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: grammar
        property: count
        parser_message: unknown type `integr`
        certain: true
---

::block when="err.detail.reason == 'grammar'"
The type string{{ err.detail.property ? " for " + err.detail.property + "" : "" }} does not parse. The SimplifiedSchema parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'convert' && err.detail.cause == 'function_type'"
`{{ err.detail.property }}` is a `function` type, which is description-only: it describes a callable and cannot type a value in a document schema. Declare a value type here instead.
::end-block

::block when="err.detail.reason == 'convert' && err.detail.cause != 'function_type'"
The type string{{ err.detail.property ? " for " + err.detail.property + "" : "" }} parses, but cannot become a JSON Schema: a constraint does not fit its type, or union arms declare different defaults. Correct the declaration shown below.
::end-block

::block when="err.detail.reason == 'slot_inadmissible'"
The slot `{{ err.detail.expression }}` produced a value this position cannot take. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_pattern_rejected'"
The slot `{{ err.detail.expression }}` produced a pattern the schema cannot use. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_not_a_type'"
The slot `{{ err.detail.expression }}` returned something that is not a type definition. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_nested'"
The slot `{{ err.detail.expression }}` returned another slot; a slot's value must be final. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_reachable'"
The slot `{{ err.detail.expression }}` returned a definition that reaches another slot; a slot's value must be final. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_local_reference'"
The slot `{{ err.detail.expression }}` returned a definition with a local `$ref`, which would change meaning once placed in this schema. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_invalid_expansion'"
The slot `{{ err.detail.expression }}` returned a value that cannot be expanded in place. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_result'"
The slot `{{ err.detail.expression }}` returned a value that cannot fill its position. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'not_a_schema_document'"
`{{ err.detail.file }}` cannot serve as a schema here: {{ err.detail.cause == "types_only" ? "it declares only named types, no $schema" : err.detail.cause == "no_schema_property" ? "it has no top-level $schema" : err.detail.cause == "not_a_mapping" ? "its top level is not a mapping" : err.detail.cause == "json_missing_dialect" ? "it is JSON without a $schema dialect declaration" : err.detail.cause == "selected_by_kind" ? "its kind selects a document definition, not a schema" : err.detail.cause == "namespace_catalog" ? "it is a namespace catalog" : err.detail.cause == "callable_catalog" ? "it is a callable catalog" : err.detail.cause == "trigger_envelope" ? "it is a schema trigger, which activates by placement and is never referenced" : err.detail.cause == "root_union_import" ? "its root is a union, which cannot supply named imports" : err.detail.cause == "reference_import" ? "its whole schema is a reference, which cannot supply named imports" : "it is not a schema definition" }}. Reference a schema definition instead.
::end-block

::block when="err.detail.reason == 'unsupported_json_dialect'"
`{{ err.detail.file }}` declares the JSON Schema dialect `{{ err.detail.value }}`. Only `https://json-schema.org/draft/2020-12/schema` is supported; declare that dialect.
::end-block

::block when="err.detail.reason == 'invalid_json_schema'"
`{{ err.detail.file }}` is not a valid Draft 2020-12 JSON Schema. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'schema_document' && !err.detail.parser_message"
The standalone schema document{{ err.detail.file ? " " + err.detail.file + "" : "" }} is malformed at the place shown below. Correct its envelope or its text so it reads as a schema.
::end-block

::block when="err.detail.reason == 'schema_document' && err.detail.parser_message"
The schema document{{ err.detail.file ? " " + err.detail.file + "" : "" }} does not parse, so it cannot be read as a schema. The parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'callable_catalog'"
A callable in this catalog fails its check: a missing or disagreeing category, a callable mixed with an ordinary type, a duplicate or colliding name, or an invalid overload. Correct the declaration shown below; other locations involved are listed with it.
::end-block

::block when="err.detail.reason == 'baseline'"
The baseline schema is not a simple object schema, so other schemas cannot be layered onto it. Make the baseline a single object of properties.
::end-block

::block when="err.detail.reason == 'build_validator'"
The schema converted, but no validator could be built from it. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'frontmatter_shape'"
The `$schema` value has an unsupported shape. Write it as a mapping of properties, a list of union arms, or a file reference.
::end-block

::block when="err.detail.reason == 'invalid_composition_target'"
`{{ err.detail.name }}` at `{{ err.detail.property }}` cannot be composed into an object: it is not a single object with declared properties. Compose only object types.
::end-block

::block when="err.detail.reason == 'invalid_example'"
The example file `{{ err.detail.reference }}` is missing, malformed, or does not match its schema. A broken example fails the schema; fix the example or the reference.
::end-block

::block when="err.detail.reason == 'trigger_match'"
A field of this schema-trigger file is malformed{{ err.detail.field ? ": " + err.detail.field : "" }}. The file may hold only `kind`, `name`, `description`, `match`, `$schema`, and `types`, and `match` must follow the trigger match grammar. Remove any other key, and correct the field the location names.
::end-block

::block when="err.detail.reason == 'kind_reserved' || err.detail.reason == 'kind_unavailable'"
No schema can be selected for `kind: {{ err.detail.name }}`: the definition that claims it failed. Fix that definition first.
::end-block

::block when="err.detail.reason == 'trigger_renamed'"
`{{ err.detail.field }}` uses `{{ err.detail.value }}`, which was renamed without an alias. Write `{{ err.detail.suggestion }}` instead.
::end-block

::block when="err.detail.reason == 'trigger_envelope_yaml'"
The schema-trigger file is not valid YAML. The YAML parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'trigger_vacuous_match'"
The schema-trigger's `match` can be satisfied by a document that has none of its keys. Add a `required` condition or a `$path` predicate outside `none`.
::end-block

::block when="err.detail.reason == 'embedded_bundle'"
The embedded schema bundle `{{ err.detail.name }}` has an unusable name or file list. This is a defect of the program that embeds it; report it.
::end-block

::block when="err.detail.reason == 'trigger_payload_not_mergeable'"
The schema-trigger payload `{{ err.detail.reference }}` is not a single object schema, so it cannot be layered onto a document's schema. Make the payload an object schema.
::end-block

::block when="err.detail.reason == 'trigger_payload_compile'"
The schema-trigger payload `{{ err.detail.reference }}` cannot be compiled into a validator. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'invalid_default'"
The default of `{{ err.detail.property }}` (schema location `{{ err.detail.schema_path }}`) does not satisfy the property's own definition. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'invalid_template'"
This event template's frontmatter is malformed at `{{ err.detail.property }}`. Correct that field so the template can be prepared.
::end-block

::block when="err.detail.reason == 'missing_simplified_envelope'"
The schema file{{ err.detail.file ? " " + err.detail.file + "" : "" }} is read as SimplifiedSchema without the `$schema` envelope it should declare. Wrap its properties under a top-level `$schema`.
::end-block

::block when="err.detail.reason == 'invalid_suggestion'"
The suggestion `{{ err.detail.name }}` is not a valid value for the property it suggests. Correct or remove it.
::end-block

::block when="err.detail.reason == 'baseline_yaml'"
The baseline schema file is not valid YAML. The YAML parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'schema_parse'"
The document's `$schema`{{ err.detail.property ? " at " + err.detail.property + "" : "" }} could not be parsed. Correct the declaration shown below.
::end-block

::block when="err.detail.reason == 'sequence_state_schema'"
The sequence's step-state schema could not be prepared. Correct the sequence's `$schema` declaration.
::end-block

::block when="err.detail.reason == 'default_preparation_failed'"
The default for `{{ err.detail.property }}`{{ err.detail.schema_path ? " (schema location " + err.detail.schema_path + ")" : "" }} could not be prepared from its {{ err.detail.via == "schema-default" ? "schema default(...)" : err.detail.via }}. Correct the default so it satisfies its definition.
::end-block

::block when="err.detail.validation_problems"
The schema check found these problems, in order:

::map err.detail.validation_problems
- `{{ i.property ? i.property : "/" }}` {{ i.reason == "missing_required" ? "is required but has no value" : i.reason == "type_mismatch" ? "has the wrong type" : i.reason == "constraint_violation" ? "breaks a rule of its declaration" : i.reason == "kind_check" ? "fails a check this kind of document adds" : i.reason == "unknown_key" ? "holds keys the schema does not declare" : i.reason == "near_miss_key" ? "holds a key the schema does not declare" : i.reason == "removed_key" ? "holds a key the schema has removed" : i.reason == "invalid_file_reference" ? "names a file that cannot be used" : "could not receive its schema default" }}{{ i.offending_properties ? ": " + as_csv(i.offending_properties) : "" }}{{ i.missing_key ? "; it lacks the key " + i.missing_key : "" }}{{ i.pattern ? "; it must match the pattern " + i.pattern : "" }}{{ is_number(i.minimum) ? "; the least value allowed is " : "" }}{{ i.minimum }}{{ is_number(i.minimum_items) ? "; the fewest items allowed is " : "" }}{{ i.minimum_items }}{{ i.union_type_mismatch ? "; no alternative of its declared type accepts a value of this type" : "" }}{{ i.suggestions ? "; did you mean " + first(i.suggestions) + "?" : "" }}{{ i.replacement ? "; the schema says to use instead: " + i.replacement : "" }}{{ i.reference ? "; the reference " + i.reference + " failed with " + i.failure : "" }}{{ i.validator_message ? "; the validator reported: " + i.validator_message : "" }}{{ i.schema_default ? "; the value is the schema default at " + i.schema_default.schema_location : "" }}{{ i.schema_default.schema_file ? " in " + i.schema_default.schema_file : "" }}{{ i.via ? " (from " + (i.via == "caller" ? "the caller" : i.via == "setter" ? "a setter" : i.via == "with" ? "a task's with: values" : i.via == "parent" ? "the parent document" : i.via == "state" ? "a value set while the document ran" : i.via == "default" ? "a default the caller supplied" : i.via == "schema-default" ? "the schema default" : i.via == "frontmatter" ? "the document's frontmatter" : i.via == "file" ? "a style file" : i.via == "composition" ? "composition" : i.via == "environment" ? "the environment" : i.via == "config" ? "the configuration" : i.via) + ")" : "" }}{{ i.description ? ". Its declaration describes it as: " + i.description : "" }}
::end-map
::end-block

::block when="err.detail.importer"
The schema file is a library that the registered bundle member `{{ err.detail.importer }}` imports.
::end-block

::block when="err.detail.file && err.detail.reason != 'not_a_schema_document' && err.detail.reason != 'unsupported_json_dialect' && err.detail.reason != 'invalid_json_schema' && err.detail.reason != 'schema_document' && err.detail.reason != 'missing_simplified_envelope'"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}

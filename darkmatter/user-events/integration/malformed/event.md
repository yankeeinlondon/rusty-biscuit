---
title: '{{ err.detail.reason == "not_a_file_reference" || err.detail.reason == "remote_reference" || err.detail.reason == "unresolvable_reference" ? "Host Registration Reference Is Malformed" : "Host Integration Is Malformed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_a_file_reference, remote_reference, unresolvable_reference, manifest_unreadable, invalid_bundle_name, manifest_not_utf8, manifest_yaml_syntax, manifest_empty, manifest_not_a_mapping, unknown_manifest_field, missing_manifest_field, manifest_contract, manifest_unjudged, reserved_member_name, unsupported_format, not_a_host_manifest, sequence_states_need_format_4, malformed_previous_format, missing_digest, missing_lifecycle, catalog_extension, missing_companion_digest, companion_already_named, stray_digest, duplicate_member, case_collision, invalid_member_path, digest_mismatch, linked_member, member_unreadable, bundle_unavailable, wrong_loader, member_not_utf8, member_yaml_syntax, member_envelope, yaml_kind_invalid, list_rendering_kinds, rows_property_undeclared, rows_property_not_list, library_invalid, not_a_schema_document, library_declares_schema, library_without_types, not_a_bundle_member, not_a_namespace_schema, namespace_invalid, namespace_name_invalid, namespace_reserved, namespace_duplicate, extend_not_current, current_extended_twice, current_member_repeated, extension_not_by_name, extension_pattern_key, builtin_member_redeclared, no_verified_companion, declared_type_unresolved, not_a_schema_trigger, trigger_invalid, trigger_payload_invalid, additive_owned_key, lifecycle_artifact_invalid, lifecycle_root_undeclared, lifecycle_host_mismatch, catalog_invalid, facts_invalid, functions_incomplete; required) -> the check that refused the registration
        reference: string -> the `register` entry as written
        name: string -> the display label of the refused member
        property: string -> the bundle member the refusal is about
        importer: string -> the member whose import reached the refused library
        value: string -> the member path or reference the check judged
        other: string -> the member or companion the value collides with
        companion: string -> the companion file the value pairs with
        os_error: string -> the operating system's own message, quoted
        catalog: enum(not_a_catalog, missing_categories, categories_shape, category_entry_shape, category_description, category_blank, duplicate_category, types_shape, no_callable, mixed_types, invalid_call_name, built_in_name, folded_name, missing_category, undeclared_category, differing_categories, template_slot, foreign_reference, callable_as_type, undeclared_reference, mutation_narrows, duplicate_overload, function_valued, untranslatable, invalid_fact, example, grammar, registration) -> which rule of callable catalogs the catalog broke
        callable: string -> the `types` entry or category the catalog rule is about
        callable_other: string -> the second name the catalog rule involves, such as a category, a referenced type, a colliding built-in or callable, or the expected `kind`
        grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads) -> which rule of the SimplifiedSchema type grammar a type string or declaration broke
        construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern) -> the part of the type grammar the failure is in
        inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern) -> what that part does not take
        type_name: string -> the type keyword the rule is about
        option: string -> the constraint or keyword the rule is about
        grammar_other: string -> the type that owns the option the grammar rule is about
        grammar_name: string -> the declared name the grammar rule is about
        count: number(integer) -> how many were written
        actual_type: string -> the YAML kind written where the grammar takes another
        expected: string[] -> what the grammar takes at the failing place
        found: string -> the rejected text as written
        limit: number(integer) -> how many the grammar takes
        position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) -> where a refused template slot stands
        parser_message: string -> the YAML or JSON parser's own message, quoted
        validator_message: string -> the manifest validator's own message, quoted
        keyword: >-
            { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) }
            -> the SimplifiedSchema keyword rule the value breaks, or the grammar verdict on a value that must be a declaration
        bundle: string -> the bundle name as written
        field: string -> the manifest field, or the member envelope field (`.`-joined) the refusal is about
        absent: boolean -> whether the envelope field is missing rather than written wrong
        version: number(integer) -> the manifest format version as written
        expected_digest: string -> the digest the manifest records
        actual_digest: string -> the digest of the member as found
        link: string -> the symbolic link on the member's path
        kinds: string[] -> the YAML kinds that render as lists
        rows_property: string -> the property a list kind names for its rows
        namespace: string -> the expression namespace as declared
        member_name: string -> the namespace member as declared
        owned_key: string -> the key an additive trigger declares that `md` owns
        root: string -> the lifecycle root the artifact names
        host: string -> the host the manifest claims
        recorded: string -> the host the lifecycle artifact records
        functions: "{ name: string(required), cause: enum(artifact_absent, artifact_unreadable, artifact_malformed, unknown_format_version, stale_catalog, missing_entry, invalid_entry, name_conflict; required), pointer: string }[]"
        cause: string -> for `catalog_invalid`, `library_invalid`, and `namespace_invalid`, the reason token of the schema refusal behind it, such as `grammar` or `callable_catalog`
        failure: enum(envelope, unresolved_schema, not_one_object) -> which part of a namespace schema is refused
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: integration/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: digest_mismatch
        reference: ./hosts/claude/host.yaml
        property: schemas/prompt.schema.yaml
        value: schemas/prompt.schema.yaml
        expected_digest: blake3:4f1c0d
        actual_digest: blake3:9a77e2
        certain: true
---

The host registration{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} is not loaded{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }}{{ err.detail.name ? " (`" + err.detail.name + "`)" : "" }}{{ err.detail.importer ? ", which `" + err.detail.importer + "` imports" : "" }}.

::block when="err.detail.reason == 'not_a_file_reference' || err.detail.reason == 'remote_reference' || err.detail.reason == 'unresolvable_reference'"
The entry {{ err.detail.reason == "not_a_file_reference" ? "is not a file reference" : err.detail.reason == "remote_reference" ? "is a URL; a host manifest must be a local file" : "cannot be resolved to a file" }}. Write the path of the host's manifest.
::end-block

::block when="err.detail.reason == 'manifest_unreadable' || err.detail.reason == 'member_unreadable'"
{{ err.detail.value ? "The member `" + err.detail.value + "`" : "The manifest" }} cannot be read. The operating system reported: `{{ err.detail.os_error }}`.
::end-block

::block when="err.detail.reason == 'manifest_not_utf8' || err.detail.reason == 'member_not_utf8' || err.detail.reason == 'manifest_yaml_syntax' || err.detail.reason == 'member_yaml_syntax' || err.detail.reason == 'not_a_host_manifest'"
{{ err.detail.reason == "manifest_not_utf8" || err.detail.reason == "manifest_yaml_syntax" || err.detail.reason == "not_a_host_manifest" ? "The manifest" : "The member" }} {{ err.detail.reason == "manifest_not_utf8" || err.detail.reason == "member_not_utf8" ? "is not UTF-8 text" : err.detail.reason == "not_a_host_manifest" ? "is not a host manifest" : "is not valid YAML" }}{{ err.detail.parser_message ? ". The parser reported: `" + err.detail.parser_message + "`" : "" }}.
::end-block

::block when="err.detail.reason == 'manifest_empty' || err.detail.reason == 'manifest_not_a_mapping' || err.detail.reason == 'manifest_unjudged'"
The manifest {{ err.detail.reason == "manifest_empty" ? "is empty" : err.detail.reason == "manifest_not_a_mapping" ? "is not a mapping" : "could not be checked against the manifest contract" }}. A host manifest is one YAML mapping.
::end-block

::block when="err.detail.reason == 'unknown_manifest_field' || err.detail.reason == 'missing_manifest_field'"
The manifest {{ err.detail.reason == "unknown_manifest_field" ? "has a field it does not define" : "lacks a required field" }}: `{{ err.detail.field }}`.
::end-block

::block when="err.detail.reason == 'manifest_contract'"
The manifest does not match the manifest contract.
::end-block

::block when="err.detail.reason == 'manifest_contract' && err.detail.validator_message"
The validator reported: `{{ err.detail.validator_message }}`.
::end-block

::block when="err.detail.reason == 'invalid_bundle_name'"
`{{ err.detail.bundle }}` is not a valid bundle name.
::end-block

::block when="err.detail.reason == 'unsupported_format' || err.detail.reason == 'sequence_states_need_format_4' || err.detail.reason == 'malformed_previous_format'"
{{ err.detail.reason == "unsupported_format" ? "The manifest declares a format this version cannot read: " : err.detail.reason == "sequence_states_need_format_4" ? "The manifest declares sequence states, which need format 4." : "The manifest uses an earlier format but does not match it." }}{{ err.detail.reason == "unsupported_format" ? err.detail.version : "" }} Regenerate the manifest with the current tooling.
::end-block

::block when="err.detail.reason == 'reserved_member_name' || err.detail.reason == 'missing_digest' || err.detail.reason == 'catalog_extension' || err.detail.reason == 'stray_digest' || err.detail.reason == 'invalid_member_path' || err.detail.reason == 'not_a_bundle_member' || err.detail.reason == 'no_verified_companion'"
The member `{{ err.detail.value }}` {{ err.detail.reason == "reserved_member_name" ? "uses a reserved name" : err.detail.reason == "missing_digest" ? "has no digest" : err.detail.reason == "catalog_extension" ? "does not have a catalog's file extension" : err.detail.reason == "stray_digest" ? "has a digest but nothing that needs one" : err.detail.reason == "invalid_member_path" ? "is not a valid member path" : err.detail.reason == "not_a_bundle_member" ? "is not a member of the bundle" : "has no verified companion" }}.
::end-block

::block when="err.detail.reason == 'missing_companion_digest' || err.detail.reason == 'companion_already_named'"
The member `{{ err.detail.value }}` pairs with `{{ err.detail.companion }}`, {{ err.detail.reason == "missing_companion_digest" ? "which has no digest" : "which `" + err.detail.other + "` already names" }}.
::end-block

::block when="err.detail.reason == 'duplicate_member' || err.detail.reason == 'case_collision'"
The member `{{ err.detail.value }}` {{ err.detail.reason == "duplicate_member" ? "is listed again as" : "differs only in letter case from" }} `{{ err.detail.other }}`. Each member must be listed once.
::end-block

::block when="err.detail.reason == 'digest_mismatch'"
The member `{{ err.detail.value }}` has changed since the manifest was written: the manifest records `{{ err.detail.expected_digest }}`, but the file hashes to `{{ err.detail.actual_digest }}`. Regenerate the manifest, or restore the file.
::end-block

::block when="err.detail.reason == 'linked_member'"
The member `{{ err.detail.value }}` is reached through the symbolic link `{{ err.detail.link }}`, which a bundle may not follow.
::end-block

::block when="err.detail.reason == 'missing_lifecycle' || err.detail.reason == 'bundle_unavailable' || err.detail.reason == 'wrong_loader' || err.detail.reason == 'member_envelope'"
{{ err.detail.reason == "missing_lifecycle" ? "The manifest names no lifecycle artifact." : err.detail.reason == "bundle_unavailable" ? "The bundle cannot be loaded." : err.detail.reason == "wrong_loader" ? "The member is read by a loader that does not accept it." : err.detail.field && err.detail.absent ? "The member's envelope lacks the required field `" + err.detail.field + "`." : err.detail.field ? "The member's envelope field `" + err.detail.field + "` is invalid." : "The member's document envelope is invalid." }}
::end-block

::block when="err.detail.reason == 'yaml_kind_invalid' || err.detail.reason == 'list_rendering_kinds' || err.detail.reason == 'rows_property_undeclared' || err.detail.reason == 'rows_property_not_list'"
{{ err.detail.reason == "yaml_kind_invalid" ? "The YAML kind definition is invalid." : err.detail.reason == "list_rendering_kinds" ? "More than one YAML kind renders as a list:" : err.detail.reason == "rows_property_undeclared" ? "The rows property `" + err.detail.rows_property + "` is not declared." : "The rows property `" + err.detail.rows_property + "` is not a list." }}
::end-block

::block when="err.detail.reason == 'list_rendering_kinds'"
::map err.detail.kinds
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.reason == 'library_invalid' || err.detail.reason == 'not_a_schema_document' || err.detail.reason == 'library_declares_schema' || err.detail.reason == 'library_without_types' || err.detail.reason == 'declared_type_unresolved'"
{{ err.detail.reason == "library_invalid" ? (err.detail.cause == "grammar" ? "A type the library declares does not parse; the rule it breaks follows. Correct that type." : "The schema reader refused the type library (`" + err.detail.cause + "`). Correct the document at the location below.") : err.detail.reason == "not_a_schema_document" ? "The member is not a schema document." : err.detail.reason == "library_declares_schema" ? "A type library may declare types but not a `$schema`." : err.detail.reason == "library_without_types" ? "The type library declares no types." : "A declared type cannot be resolved." }}
::end-block

::block when="err.detail.reason == 'not_a_namespace_schema' || err.detail.reason == 'namespace_invalid' || err.detail.reason == 'current_extended_twice' || err.detail.reason == 'extension_not_by_name'"
{{ err.detail.reason == "not_a_namespace_schema" ? "The member is not a namespace schema." : err.detail.reason == "namespace_invalid" ? (err.detail.failure == "not_one_object" ? "The namespace's `$schema` must describe one object, and it resolves to something else. Write it as a mapping of the namespace's members." : err.detail.failure == "unresolved_schema" ? "The namespace's `$schema` does not resolve" + (err.detail.cause ? " (`" + err.detail.cause + "`)" : "") + ". Correct the reference it names." : (err.detail.cause == "grammar" ? "A type the namespace schema declares does not parse; the rule it breaks follows. Correct that type." : "The namespace schema's envelope is refused" + (err.detail.cause ? " (`" + err.detail.cause + "`)" : "") + ". Correct the document at the location below.")) : err.detail.reason == "current_extended_twice" ? "The current namespace is extended more than once." : "A namespace extension must name the namespace it extends." }}
::end-block

::block when="err.detail.reason == 'namespace_name_invalid' || err.detail.reason == 'namespace_reserved' || err.detail.reason == 'namespace_duplicate' || err.detail.reason == 'extend_not_current'"
The namespace `{{ err.detail.namespace }}` {{ err.detail.reason == "namespace_name_invalid" ? "is not a valid namespace name" : err.detail.reason == "namespace_reserved" ? "is reserved" : err.detail.reason == "namespace_duplicate" ? "is declared more than once" : "is extended, but only the current namespace may be" }}.
::end-block

::block when="err.detail.reason == 'current_member_repeated' || err.detail.reason == 'extension_pattern_key' || err.detail.reason == 'builtin_member_redeclared'"
The namespace member `{{ err.detail.member_name }}` {{ err.detail.reason == "current_member_repeated" ? "is declared more than once" : err.detail.reason == "extension_pattern_key" ? "is a pattern key, which an extension may not declare" : "redeclares a built-in member" }}.
::end-block

::block when="err.detail.reason == 'not_a_schema_trigger' || err.detail.reason == 'trigger_invalid' || err.detail.reason == 'trigger_payload_invalid'"
{{ err.detail.reason == "not_a_schema_trigger" ? "The member is not a schema trigger." : err.detail.reason == "trigger_invalid" ? "The schema trigger is invalid." : "The schema trigger's payload is invalid." }}
::end-block

::block when="err.detail.reason == 'additive_owned_key'"
The additive schema trigger declares `{{ err.detail.owned_key }}`, which `md` owns as a frontmatter property, lifecycle event, or global. An additive trigger types its keys beneath every host, so it may not retype one `md` owns. Rename the key, or register the trigger without `registration-mode: additive`.
::end-block

::block when="err.detail.reason == 'lifecycle_artifact_invalid' || err.detail.reason == 'lifecycle_root_undeclared' || err.detail.reason == 'lifecycle_host_mismatch'"
{{ err.detail.reason == "lifecycle_artifact_invalid" ? "The lifecycle artifact is invalid." : err.detail.reason == "lifecycle_root_undeclared" ? "The lifecycle artifact names the root `" + err.detail.root + "`, which the manifest does not declare." : "The lifecycle artifact records the host `" + err.detail.recorded + "`, but the manifest claims `" + err.detail.host + "`." }} Regenerate the artifact.
::end-block

::block when="err.detail.reason == 'catalog_invalid'"
The expression catalog does not load: {{ err.detail.cause == "grammar" ? "a type it declares does not parse; the rule it breaks follows. Correct that type" : err.detail.cause == "callable_catalog" ? "a declaration at the location below breaks a rule of expression catalogs; the rule follows" : "the schema reader refused it (`" + err.detail.cause + "`). Correct the catalog document" }}, then regenerate its facts artifact and republish the registration.
::end-block

::block when="err.detail.reason == 'facts_invalid'"
The function facts artifact is invalid.
::end-block

::block when="err.detail.reason == 'functions_incomplete'"
These expression functions are incomplete, each for the reason beside it:

::map err.detail.functions
- `{{ i.name }}`: {{ i.cause == "artifact_absent" ? "the catalog has no facts artifact; generate it and publish it beside the catalog" : i.cause == "artifact_unreadable" ? "the facts artifact is not UTF-8 text; regenerate it" : i.cause == "unknown_format_version" ? "the facts artifact is written in a format version this Darkmatter does not read; update Darkmatter, or regenerate the artifact with the host tool that matches it" : i.cause == "stale_catalog" ? "the facts artifact was generated from another revision of the catalog; regenerate it from the catalog as published" : i.cause == "missing_entry" ? "the facts artifact has no entry for it; regenerate the artifact" : i.cause == "invalid_entry" ? "its entry in the facts artifact is not one the reader accepts; regenerate the artifact instead of editing it" : i.cause == "name_conflict" ? "a name in the facts artifact is claimed twice; keep one declaration of it" : "the facts artifact is not in the artifact's form; regenerate it instead of editing it" }}{{ i.pointer ? " (at `" + i.pointer + "`)" : "" }}
::end-map
::end-block

Fix the host's manifest or bundle at the location below; the rest of its registrations still load.

::code {{ err.location }}

::block when="err.detail.catalog"
{{ err.detail.catalog == "not_a_catalog" ? "The file is not a callable catalog of the expected kind" + (err.detail.callable_other ? " (`kind: " + err.detail.callable_other + "`)" : "") + ". Declare that `kind` at its top level." : err.detail.catalog == "missing_categories" ? "The catalog has no `categories:` list. Add one that lists every category its callables name." : err.detail.catalog == "categories_shape" ? "`categories` is not a list. Write it as a list of category entries." : err.detail.catalog == "category_entry_shape" ? "A `categories` entry is not text. Write each entry as `name` or `name -> description`." : err.detail.catalog == "category_description" ? "A `categories` entry ends in `->` with no description. Add the description, or remove the `->`." : err.detail.catalog == "category_blank" ? "A `categories` entry has a blank name. Give the category a name." : err.detail.catalog == "duplicate_category" ? "The category `" + err.detail.callable + "` is listed twice. Keep one entry." : err.detail.catalog == "types_shape" ? "`types` is not a mapping of named types. Write it as a mapping from each name to its type." : err.detail.catalog == "no_callable" ? "`types` declares no callable. Add at least one `function(...)` entry." : err.detail.catalog == "mixed_types" ? "`" + err.detail.callable + "` mixes `function(...)` options with other types. A callable is one `function` or a union of them; move the other types to a helper entry." : err.detail.catalog == "invalid_call_name" ? "`" + err.detail.callable + "` cannot be written as a call name in an expression. Rename it to an identifier." : err.detail.catalog == "built_in_name" ? "`" + err.detail.callable + "` reuses a name the built-in function `" + err.detail.callable_other + "` already owns. Rename it." : err.detail.catalog == "folded_name" ? "`" + err.detail.callable + "` and `" + err.detail.callable_other + "` are the same callable name, because names are matched without regard to ASCII case. Rename one." : err.detail.catalog == "missing_category" ? "No overload of `" + err.detail.callable + "` names a `category(...)`. Add one to at least one overload." : err.detail.catalog == "undeclared_category" ? "`" + err.detail.callable + "` names the category `" + err.detail.callable_other + "`, which `categories:` does not list. List it, or correct the name." : err.detail.catalog == "differing_categories" ? "The overloads of `" + err.detail.callable + "` name different categories. Name one category for all of them." : err.detail.catalog == "template_slot" ? "`" + err.detail.callable + "` holds a template slot. A callable catalog is read passively and resolves no slot; write the type literally." : err.detail.catalog == "foreign_reference" ? "`" + err.detail.callable + "` references `" + err.detail.callable_other + "`, a type of another file. A callable catalog resolves only its own helper types; declare the type in this catalog." : err.detail.catalog == "callable_as_type" ? "`" + err.detail.callable + "` uses the callable `" + err.detail.callable_other + "` as a type. Only helper types can be referenced; reference a helper instead." : err.detail.catalog == "undeclared_reference" ? "`" + err.detail.callable + "` references `" + err.detail.callable_other + "`, which this catalog does not declare. Declare it under `types`, or correct the name." : err.detail.catalog == "mutation_narrows" ? "The mutation `" + err.detail.callable + "` declares `narrows(...)`. Narrowing describes what an expression guard proves; remove it." : err.detail.catalog == "duplicate_overload" ? "Two overloads of `" + err.detail.callable + "` accept exactly the same call. Remove one, or change its parameters." : err.detail.catalog == "function_valued" ? "An overload of `" + err.detail.callable + "` takes or returns a function value, which no call can supply. Use a value type there." : err.detail.catalog == "untranslatable" ? "An overload of `" + err.detail.callable + "` declares a parameter or return type a call cannot be bound to. Simplify that type." : err.detail.catalog == "invalid_fact" ? "The `narrows` facts of `" + err.detail.callable + "`'s overloads do not form one fact. Declare the same fact on every overload." : err.detail.catalog == "example" ? "An example of `" + err.detail.callable + "` cannot be read, or does not fit the signature it sits on. Correct the example." : err.detail.catalog == "grammar" ? "A type string of the catalog does not parse; the rule it breaks follows." : "`" + err.detail.callable + "` breaks a registration rule of callables. Correct the declaration." }}
::end-block

::block when="err.detail.grammar == 'unexpected'"
{{ err.detail.found ? "`" + err.detail.found + "` is not what the grammar takes at that place." : "The text ends before it is complete." }}
::end-block

::block when="err.detail.grammar == 'unclosed'"
A delimiter is opened and never closed. Add the closing delimiter.
::end-block

::block when="err.detail.grammar == 'missing'"
A part the grammar needs there is absent. Add it.
::end-block

::block when="err.detail.grammar == 'argument_count'"
`{{ err.detail.option }}` takes {{ err.detail.limit }} argument{{ err.detail.limit == 1 ? "" : "s" }}{{ is_number(err.detail.count) ? ", and " + err.detail.count + " are written" : ", and more are written" }}. Write exactly that many.
::end-block

::block when="err.detail.grammar == 'no_arguments'"
`{{ err.detail.option }}` is a flag and takes no arguments. Write it without parentheses.
::end-block

::block when="err.detail.grammar == 'missing_arguments'"
`{{ err.detail.option }}` needs at least one argument. Write its value inside parentheses.
::end-block

::block when="err.detail.grammar == 'unknown_option'"
`{{ err.detail.option }}` is not a constraint{{ err.detail.type_name ? " of `" + err.detail.type_name + "`" : "" }}. Correct its spelling or remove it.
::end-block

::block when="err.detail.grammar == 'option_not_valid'"
`{{ err.detail.option }}` does not apply{{ err.detail.type_name ? " to `" + err.detail.type_name + "`" : " to this type" }}{{ err.detail.construct == "list" ? " at the list level" : "" }}{{ err.detail.grammar_other ? "; it is an option of `" + err.detail.grammar_other + "`" : "" }}. Remove it, or change the type to one that takes it.
::end-block

::block when="err.detail.grammar == 'option_order'"
`{{ err.detail.option }}` is an `alphanumeric` option, and options are written before the first `;`. Move it in front of the constraints.
::end-block

::block when="err.detail.grammar == 'invalid_argument'"
{{ err.detail.found ? "`" + err.detail.found + "`" : "The value written" }} is not an argument `{{ err.detail.option }}` takes{{ err.detail.type_name ? " on `" + err.detail.type_name + "`" : "" }}{{ err.detail.grammar_name ? " for `" + err.detail.grammar_name + "`" : "" }}. Correct the argument.
::end-block

::block when="err.detail.grammar == 'duplicate'"
{{ err.detail.grammar_name ? "`" + err.detail.grammar_name + "`" : err.detail.option ? "`" + err.detail.option + "`" : "An entry" }} is written more than once where the grammar takes it once. Keep one.
::end-block

::block when="err.detail.grammar == 'conflict'"
`{{ err.detail.option }}` cannot be combined with the other entries written beside it. Write it alone, or remove it.
::end-block

::block when="err.detail.grammar == 'required_after_optional'"
A required entry follows an optional one. Move every optional entry after the required ones.
::end-block

::block when="err.detail.grammar == 'not_last'"
It must be the last entry of its list. Move it to the end.
::end-block

::block when="err.detail.grammar == 'optional_not_allowed'"
`?` is written where nothing can be optional. Remove it; a property is optional unless it is `required`.
::end-block

::block when="err.detail.grammar == 'union_not_allowed'"
A `|` union is written where one type is needed. Write a single type, or group the union in parentheses.
::end-block

::block when="err.detail.grammar == 'not_allowed'"
It does not take {{ err.detail.inner == "constraint_list" ? "a constraint list" : err.detail.inner == "list" ? "a second `[]`; group a union of options instead" : err.detail.inner == "name" ? "a name: its entries are positional" : err.detail.inner == "inline_example" ? "an inline `example(call => result)`, which only a `function` type takes" : err.detail.inner == "slot" ? "a template slot" : err.detail.inner == "description" ? "a `->` description" : err.detail.inner == "type_name" ? "a named type; write a self-contained type" : err.detail.inner == "constraints_block" ? "`$constraints`, which belongs inside a declaration's object" : err.detail.inner == "pattern_key" ? "a pattern key, which belongs inside a declaration's object" : err.detail.inner == "removed_declaration" ? "a `removed(...)` declaration, which belongs to a property of an object" : err.detail.inner == "property_name" ? "that key: it applies only to a named property" : "what is written there" }}{{ err.detail.grammar_name ? " (`" + err.detail.grammar_name + "`)" : "" }}{{ err.detail.type_name ? " on `" + err.detail.type_name + "`" : "" }}. Remove it.
::end-block

::block when="err.detail.grammar == 'nesting_limit'"
It nests more than {{ err.detail.limit }} levels deep. Flatten it, or move an inner level into a named type.
::end-block

::block when="err.detail.grammar == 'invalid_value'"
{{ err.detail.found ? "`" + err.detail.found + "`" : "The value written" }} cannot be written there. Correct it.
::end-block

::block when="err.detail.grammar == 'slot_position'"
A template slot is written where none is allowed (`{{ err.detail.position }}`). {{ err.detail.position == "unquoted" ? "Quote the slot so the YAML reads it as text." : err.detail.position == "partial_argument" || err.detail.position == "partial_element" ? "Make the slot the whole argument or list element." : "A template type may be a property's type, a property-level union option, or a tuple element; write the name literally everywhere else." }}
::end-block

::block when="err.detail.grammar == 'removed'"
`{{ err.detail.option }}` is no longer part of the language. Use one of the replacements listed below.
::end-block

::block when="err.detail.grammar == 'built_in_type'"
`{{ err.detail.type_name }}` is a built-in type, which has no members to compose. Write `{{ err.detail.type_name }}@this` to compose a local type of that name.
::end-block

::block when="err.detail.grammar == 'invalid_expression'"
{{ err.detail.found ? "`" + err.detail.found + "`" : "The expression written there" }} is not a valid expression. Correct it.
::end-block

::block when="err.detail.grammar == 'wrong_shape'"
The YAML value there is {{ err.detail.actual_type ? "a `" + err.detail.actual_type + "`" : "the wrong kind" }}. Write one of the kinds listed below.
::end-block

::block when="err.detail.grammar == 'narrows_returns'"
`narrows` requires exactly `returns(boolean)`. Change the return type, or remove `narrows`.
::end-block

::block when="err.detail.grammar == 'narrows_unknown_parameter'"
`narrows` names the parameter `{{ err.detail.grammar_name }}`, which the function does not declare. Name a declared parameter.
::end-block

::block when="err.detail.grammar == 'narrows_rest_parameter'"
`narrows` names `{{ err.detail.grammar_name }}`, a rest parameter. Name a single parameter.
::end-block

::block when="err.detail.grammar == 'narrows_family'"
A `true-iff` fact needs `null` or the bare type of one value family, and `{{ err.detail.found }}` is neither. Use `true-implies` for a refinement.
::end-block

::block when="err.detail.grammar == 'narrows_missing_overload'"
One overload declares `narrows` and another does not. Declare the same fact on every overload.
::end-block

::block when="err.detail.grammar == 'narrows_differing_overloads'"
Two overloads declare different `narrows` facts. Declare the same fact on every overload.
::end-block

::block when="err.detail.grammar && err.detail.expected"
The grammar takes {{ err.detail.grammar == "removed" ? "these instead" : "one of these there" }}:

::map err.detail.expected
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.grammar && err.detail.construct && err.detail.construct != 'list'"
The failure is in {{ err.detail.construct == "type_expression" ? "the type expression itself" : err.detail.construct == "type_name" ? "a type name" : err.detail.construct == "union" ? "a `|` union" : err.detail.construct == "group" ? "a parenthesized group" : err.detail.construct == "tuple" ? "a `tuple([...])` element list" : err.detail.construct == "tuple_spread" ? "a tuple spread (`...T[]`)" : err.detail.construct == "function" ? "a `function(...)` signature" : err.detail.construct == "parameters" ? "the `parameters(...)` of a function" : err.detail.construct == "rest_parameter" ? "a rest parameter (`...name`)" : err.detail.construct == "returns" ? "the `returns(...)` of a function" : err.detail.construct == "narrows" ? "the `narrows(...)` of a function" : err.detail.construct == "category" ? "`category(...)`" : err.detail.construct == "operands" ? "`operands(...)`" : err.detail.construct == "example" ? "`example(...)`" : err.detail.construct == "inline_example" ? "an inline `example(call => result)`" : err.detail.construct == "inline_object" ? "an inline object" : err.detail.construct == "composition" ? "a composition operand (`...Name`)" : err.detail.construct == "extends" ? "`$extends`" : err.detail.construct == "pattern_key" ? "a pattern key" : err.detail.construct == "description" ? "a `->` description" : err.detail.construct == "constraint_list" ? "a constraint list" : err.detail.construct == "alphanumeric_options" ? "the options of `alphanumeric`" : err.detail.construct == "enum_members" ? "the members of an `enum`" : err.detail.construct == "literal" ? "a `literal(...)` value" : err.detail.construct == "default" ? "a `default(...)` value" : err.detail.construct == "argument_list" ? "an argument list" : err.detail.construct == "import" ? "an imported type reference (`Name@file`)" : err.detail.construct == "slot" ? "a template slot" : err.detail.construct == "property_declaration" ? "`property(...)`" : err.detail.construct == "suggest" ? "`suggest(...)`" : err.detail.construct == "quoted_string" ? "a quoted string" : err.detail.construct == "root" ? "the `$schema` value" : err.detail.construct == "root_union" ? "a root `$schema` union" : err.detail.construct == "property_union" ? "a property-level union (a YAML list of options)" : err.detail.construct == "property_value" ? "a property's value" : err.detail.construct == "property_map" ? "a mapping of property names to types" : err.detail.construct == "property_name" ? "a property name" : err.detail.construct == "types_table" ? "the `types` table" : err.detail.construct == "object_description" ? "`$description`" : err.detail.construct == "removed_declaration" ? "a `removed(...)` declaration" : err.detail.construct == "advise_unknown_keys" ? "`$advise-unknown-keys`" : err.detail.construct == "key_advice_scope" ? "`$key-advice-scope`" : err.detail.construct == "constraints_block" ? "`$constraints`" : err.detail.construct == "schema_object" ? "a nested schema object" : err.detail.construct == "overload" ? "the overloads of a function" : "a `pattern`" }}.
::end-block

::block when="err.detail.keyword.rule == 'integer_magnitude'"
The number is too large for `number(integer)`: an integer's magnitude must be below 2^64. Write a smaller number.
::end-block

::block when="err.detail.keyword.rule == 'url_scheme'"
The URL's scheme is not one the declaration allows. Use one of these:

::map err.detail.keyword.allowed
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.keyword.rule == 'match_arm'"
The file name is outside every `match(...)` group of the schema alternative it was checked against. Name a file one of these matches:

::map err.detail.keyword.allowed
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.keyword.rule == 'datetime_format'"
The value is not an ISO 8601 date and time. Write one such as `2026-01-31T09:30:00Z`.
::end-block

::block when="err.detail.keyword.rule == 'time_format'"
The value is not an ISO 8601 time. Write one such as `09:30:00`.
::end-block

::block when="err.detail.keyword.rule == 'declaration_unparsed'"
The value could not be read as a SimplifiedSchema declaration. Write a type string or a schema mapping.
::end-block

::block when="err.detail.keyword.rule == 'declaration_form'"
{{ err.detail.keyword.name ? "The declaration of `" + err.detail.keyword.name + "`" : "The definition" }}{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must use one of the forms listed below{{ err.detail.keyword.found ? "; `" + err.detail.keyword.found + "` does not denote non-empty strings" : "" }}.

::map err.detail.keyword.expected
- `{{ i }}(...)`
::end-map
::end-block

::block when="err.detail.keyword.rule == 'declaration_not_required'"
{{ err.detail.keyword.name ? "The declaration of `" + err.detail.keyword.name + "`" : "The definition" }}{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must be declared `required`, with no alternative that admits null. Add `required`, and remove any `| null`.
::end-block

::block when="err.detail.keyword.rule == 'declaration_not_container'"
{{ err.detail.keyword.name ? "The declaration of `" + err.detail.keyword.name + "`" : "The definition" }}{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must denote a container (an array, tuple, object, or dictionary, optionally `| null`), and `{{ err.detail.keyword.found }}` does not. Declare a container type.
::end-block

::block when="err.detail.keyword.rule == 'declaration_not_mapping'"
The declaration must be a mapping, and a {{ err.detail.keyword.actual_type }} is written. Write a mapping of names to declarations.
::end-block

::block when="err.detail.keyword.rule == 'declaration_missing_property'"
The schema{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must declare `{{ err.detail.keyword.name }}`. Add that property.
::end-block

::block when="err.detail.keyword.rule == 'error_record'"
The value is not a complete error record. Write every field the event with its `code` records, with the types that event declares.
::end-block

::block when="err.detail.keyword.grammar"
The value is not a valid SimplifiedSchema declaration.
::end-block

::block when="err.detail.keyword.grammar == 'unexpected'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "` is not what the grammar takes at that place." : "The text ends before it is complete." }}
::end-block

::block when="err.detail.keyword.grammar == 'unclosed'"
A delimiter is opened and never closed. Add the closing delimiter.
::end-block

::block when="err.detail.keyword.grammar == 'missing'"
A part the grammar needs there is absent. Add it.
::end-block

::block when="err.detail.keyword.grammar == 'argument_count'"
`{{ err.detail.keyword.option }}` takes {{ err.detail.keyword.limit }} argument{{ err.detail.keyword.limit == 1 ? "" : "s" }}{{ is_number(err.detail.keyword.count) ? ", and " + err.detail.keyword.count + " are written" : ", and more are written" }}. Write exactly that many.
::end-block

::block when="err.detail.keyword.grammar == 'no_arguments'"
`{{ err.detail.keyword.option }}` is a flag and takes no arguments. Write it without parentheses.
::end-block

::block when="err.detail.keyword.grammar == 'missing_arguments'"
`{{ err.detail.keyword.option }}` needs at least one argument. Write its value inside parentheses.
::end-block

::block when="err.detail.keyword.grammar == 'unknown_option'"
`{{ err.detail.keyword.option }}` is not a constraint{{ err.detail.keyword.type_name ? " of `" + err.detail.keyword.type_name + "`" : "" }}. Correct its spelling or remove it.
::end-block

::block when="err.detail.keyword.grammar == 'option_not_valid'"
`{{ err.detail.keyword.option }}` does not apply{{ err.detail.keyword.type_name ? " to `" + err.detail.keyword.type_name + "`" : " to this type" }}{{ err.detail.keyword.construct == "list" ? " at the list level" : "" }}{{ err.detail.keyword.other ? "; it is an option of `" + err.detail.keyword.other + "`" : "" }}. Remove it, or change the type to one that takes it.
::end-block

::block when="err.detail.keyword.grammar == 'option_order'"
`{{ err.detail.keyword.option }}` is an `alphanumeric` option, and options are written before the first `;`. Move it in front of the constraints.
::end-block

::block when="err.detail.keyword.grammar == 'invalid_argument'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "`" : "The value written" }} is not an argument `{{ err.detail.keyword.option }}` takes{{ err.detail.keyword.type_name ? " on `" + err.detail.keyword.type_name + "`" : "" }}{{ err.detail.keyword.name ? " for `" + err.detail.keyword.name + "`" : "" }}. Correct the argument.
::end-block

::block when="err.detail.keyword.grammar == 'duplicate'"
{{ err.detail.keyword.name ? "`" + err.detail.keyword.name + "`" : err.detail.keyword.option ? "`" + err.detail.keyword.option + "`" : "An entry" }} is written more than once where the grammar takes it once. Keep one.
::end-block

::block when="err.detail.keyword.grammar == 'conflict'"
`{{ err.detail.keyword.option }}` cannot be combined with the other entries written beside it. Write it alone, or remove it.
::end-block

::block when="err.detail.keyword.grammar == 'required_after_optional'"
A required entry follows an optional one. Move every optional entry after the required ones.
::end-block

::block when="err.detail.keyword.grammar == 'not_last'"
It must be the last entry of its list. Move it to the end.
::end-block

::block when="err.detail.keyword.grammar == 'optional_not_allowed'"
`?` is written where nothing can be optional. Remove it; a property is optional unless it is `required`.
::end-block

::block when="err.detail.keyword.grammar == 'union_not_allowed'"
A `|` union is written where one type is needed. Write a single type, or group the union in parentheses.
::end-block

::block when="err.detail.keyword.grammar == 'not_allowed'"
It does not take {{ err.detail.keyword.inner == "constraint_list" ? "a constraint list" : err.detail.keyword.inner == "list" ? "a second `[]`; group a union of options instead" : err.detail.keyword.inner == "name" ? "a name: its entries are positional" : err.detail.keyword.inner == "inline_example" ? "an inline `example(call => result)`, which only a `function` type takes" : err.detail.keyword.inner == "slot" ? "a template slot" : err.detail.keyword.inner == "description" ? "a `->` description" : err.detail.keyword.inner == "type_name" ? "a named type; write a self-contained type" : err.detail.keyword.inner == "constraints_block" ? "`$constraints`, which belongs inside a declaration's object" : err.detail.keyword.inner == "pattern_key" ? "a pattern key, which belongs inside a declaration's object" : err.detail.keyword.inner == "removed_declaration" ? "a `removed(...)` declaration, which belongs to a property of an object" : err.detail.keyword.inner == "property_name" ? "that key: it applies only to a named property" : "what is written there" }}{{ err.detail.keyword.name ? " (`" + err.detail.keyword.name + "`)" : "" }}{{ err.detail.keyword.type_name ? " on `" + err.detail.keyword.type_name + "`" : "" }}. Remove it.
::end-block

::block when="err.detail.keyword.grammar == 'nesting_limit'"
It nests more than {{ err.detail.keyword.limit }} levels deep. Flatten it, or move an inner level into a named type.
::end-block

::block when="err.detail.keyword.grammar == 'invalid_value'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "`" : "The value written" }} cannot be written there. Correct it.
::end-block

::block when="err.detail.keyword.grammar == 'slot_position'"
A template slot is written where none is allowed (`{{ err.detail.keyword.position }}`). {{ err.detail.keyword.position == "unquoted" ? "Quote the slot so the YAML reads it as text." : err.detail.keyword.position == "partial_argument" || err.detail.keyword.position == "partial_element" ? "Make the slot the whole argument or list element." : "A template type may be a property's type, a property-level union option, or a tuple element; write the name literally everywhere else." }}
::end-block

::block when="err.detail.keyword.grammar == 'removed'"
`{{ err.detail.keyword.option }}` is no longer part of the language. Use one of the replacements listed below.
::end-block

::block when="err.detail.keyword.grammar == 'built_in_type'"
`{{ err.detail.keyword.type_name }}` is a built-in type, which has no members to compose. Write `{{ err.detail.keyword.type_name }}@this` to compose a local type of that name.
::end-block

::block when="err.detail.keyword.grammar == 'invalid_expression'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "`" : "The expression written there" }} is not a valid expression. Correct it.
::end-block

::block when="err.detail.keyword.grammar == 'wrong_shape'"
The YAML value there is {{ err.detail.keyword.actual_type ? "a `" + err.detail.keyword.actual_type + "`" : "the wrong kind" }}. Write one of the kinds listed below.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_returns'"
`narrows` requires exactly `returns(boolean)`. Change the return type, or remove `narrows`.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_unknown_parameter'"
`narrows` names the parameter `{{ err.detail.keyword.name }}`, which the function does not declare. Name a declared parameter.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_rest_parameter'"
`narrows` names `{{ err.detail.keyword.name }}`, a rest parameter. Name a single parameter.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_family'"
A `true-iff` fact needs `null` or the bare type of one value family, and `{{ err.detail.keyword.found }}` is neither. Use `true-implies` for a refinement.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_missing_overload'"
One overload declares `narrows` and another does not. Declare the same fact on every overload.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_differing_overloads'"
Two overloads declare different `narrows` facts. Declare the same fact on every overload.
::end-block

::block when="err.detail.keyword.grammar && err.detail.keyword.expected"
The grammar takes {{ err.detail.keyword.grammar == "removed" ? "these instead" : "one of these there" }}:

::map err.detail.keyword.expected
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.keyword.grammar && err.detail.keyword.construct && err.detail.keyword.construct != 'list'"
The failure is in {{ err.detail.keyword.construct == "type_expression" ? "the type expression itself" : err.detail.keyword.construct == "type_name" ? "a type name" : err.detail.keyword.construct == "union" ? "a `|` union" : err.detail.keyword.construct == "group" ? "a parenthesized group" : err.detail.keyword.construct == "tuple" ? "a `tuple([...])` element list" : err.detail.keyword.construct == "tuple_spread" ? "a tuple spread (`...T[]`)" : err.detail.keyword.construct == "function" ? "a `function(...)` signature" : err.detail.keyword.construct == "parameters" ? "the `parameters(...)` of a function" : err.detail.keyword.construct == "rest_parameter" ? "a rest parameter (`...name`)" : err.detail.keyword.construct == "returns" ? "the `returns(...)` of a function" : err.detail.keyword.construct == "narrows" ? "the `narrows(...)` of a function" : err.detail.keyword.construct == "category" ? "`category(...)`" : err.detail.keyword.construct == "operands" ? "`operands(...)`" : err.detail.keyword.construct == "example" ? "`example(...)`" : err.detail.keyword.construct == "inline_example" ? "an inline `example(call => result)`" : err.detail.keyword.construct == "inline_object" ? "an inline object" : err.detail.keyword.construct == "composition" ? "a composition operand (`...Name`)" : err.detail.keyword.construct == "extends" ? "`$extends`" : err.detail.keyword.construct == "pattern_key" ? "a pattern key" : err.detail.keyword.construct == "description" ? "a `->` description" : err.detail.keyword.construct == "constraint_list" ? "a constraint list" : err.detail.keyword.construct == "alphanumeric_options" ? "the options of `alphanumeric`" : err.detail.keyword.construct == "enum_members" ? "the members of an `enum`" : err.detail.keyword.construct == "literal" ? "a `literal(...)` value" : err.detail.keyword.construct == "default" ? "a `default(...)` value" : err.detail.keyword.construct == "argument_list" ? "an argument list" : err.detail.keyword.construct == "import" ? "an imported type reference (`Name@file`)" : err.detail.keyword.construct == "slot" ? "a template slot" : err.detail.keyword.construct == "property_declaration" ? "`property(...)`" : err.detail.keyword.construct == "suggest" ? "`suggest(...)`" : err.detail.keyword.construct == "quoted_string" ? "a quoted string" : err.detail.keyword.construct == "root" ? "the `$schema` value" : err.detail.keyword.construct == "root_union" ? "a root `$schema` union" : err.detail.keyword.construct == "property_union" ? "a property-level union (a YAML list of options)" : err.detail.keyword.construct == "property_value" ? "a property's value" : err.detail.keyword.construct == "property_map" ? "a mapping of property names to types" : err.detail.keyword.construct == "property_name" ? "a property name" : err.detail.keyword.construct == "types_table" ? "the `types` table" : err.detail.keyword.construct == "object_description" ? "`$description`" : err.detail.keyword.construct == "removed_declaration" ? "a `removed(...)` declaration" : err.detail.keyword.construct == "advise_unknown_keys" ? "`$advise-unknown-keys`" : err.detail.keyword.construct == "key_advice_scope" ? "`$key-advice-scope`" : err.detail.keyword.construct == "constraints_block" ? "`$constraints`" : err.detail.keyword.construct == "schema_object" ? "a nested schema object" : err.detail.keyword.construct == "overload" ? "the overloads of a function" : "a `pattern`" }}.
::end-block

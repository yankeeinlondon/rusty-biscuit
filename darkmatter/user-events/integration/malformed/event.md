---
title: '{{ err.detail.reason == "not_a_file_reference" || err.detail.reason == "remote_reference" || err.detail.reason == "unresolvable_reference" ? "Host Registration Reference Is Malformed" : "Host Integration Is Malformed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_a_file_reference, remote_reference, unresolvable_reference, manifest_unreadable, invalid_bundle_name, manifest_not_utf8, manifest_yaml_syntax, manifest_empty, manifest_not_a_mapping, unknown_manifest_field, missing_manifest_field, manifest_contract, manifest_unjudged, reserved_member_name, unsupported_format, not_a_host_manifest, sequence_states_need_format_4, malformed_previous_format, missing_digest, missing_lifecycle, catalog_extension, missing_companion_digest, companion_already_named, stray_digest, duplicate_member, case_collision, invalid_member_path, digest_mismatch, linked_member, member_unreadable, bundle_unavailable, wrong_loader, member_not_utf8, member_yaml_syntax, member_envelope, yaml_kind_invalid, list_rendering_kinds, rows_property_undeclared, rows_property_not_list, library_invalid, not_a_schema_document, library_declares_schema, library_without_types, not_a_bundle_member, not_a_namespace_schema, namespace_invalid, namespace_name_invalid, namespace_reserved, namespace_duplicate, extend_not_current, current_extended_twice, current_member_repeated, extension_not_by_name, extension_pattern_key, builtin_member_redeclared, no_verified_companion, declared_type_unresolved, not_a_schema_trigger, trigger_invalid, trigger_payload_invalid, lifecycle_artifact_invalid, lifecycle_root_undeclared, lifecycle_host_mismatch, catalog_invalid, facts_invalid, functions_incomplete; required) -> the check that refused the registration
        reference: string -> the `register` entry as written
        name: string -> the display label of the refused member
        property: string -> the bundle member the refusal is about
        importer: string -> the member whose import reached the refused library
        value: string -> the member path or reference the check judged
        other: string -> the member or companion the value collides with
        companion: string -> the companion file the value pairs with
        os_error: string -> the operating system's own message, quoted
        parser_message: string -> the parser's own message, quoted
        validator_message: string -> the manifest validator's own message, quoted
        bundle: string -> the bundle name as written
        field: string -> the manifest field, or the member envelope field (`.`-joined) the refusal is about
        absent: boolean -> whether the envelope field is missing rather than written wrong
        version: number -> the manifest format version as written
        expected_digest: string -> the digest the manifest records
        actual_digest: string -> the digest of the member as found
        link: string -> the symbolic link on the member's path
        kinds: string[] -> the YAML kinds that render as lists
        rows_property: string -> the property a list kind names for its rows
        namespace: string -> the expression namespace as declared
        member_name: string -> the namespace member as declared
        root: string -> the lifecycle root the artifact names
        host: string -> the host the manifest claims
        recorded: string -> the host the lifecycle artifact records
        functions: string[] -> the expression functions left incomplete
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
The manifest does not match the manifest contract. The validator reported: `{{ err.detail.validator_message }}`.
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
{{ err.detail.reason == "library_invalid" ? "The type library is invalid." : err.detail.reason == "not_a_schema_document" ? "The member is not a schema document." : err.detail.reason == "library_declares_schema" ? "A type library may declare types but not a `$schema`." : err.detail.reason == "library_without_types" ? "The type library declares no types." : "A declared type cannot be resolved." }}
::end-block

::block when="err.detail.reason == 'not_a_namespace_schema' || err.detail.reason == 'namespace_invalid' || err.detail.reason == 'current_extended_twice' || err.detail.reason == 'extension_not_by_name'"
{{ err.detail.reason == "not_a_namespace_schema" ? "The member is not a namespace schema." : err.detail.reason == "namespace_invalid" ? "The namespace schema is invalid." : err.detail.reason == "current_extended_twice" ? "The current namespace is extended more than once." : "A namespace extension must name the namespace it extends." }}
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

::block when="err.detail.reason == 'lifecycle_artifact_invalid' || err.detail.reason == 'lifecycle_root_undeclared' || err.detail.reason == 'lifecycle_host_mismatch'"
{{ err.detail.reason == "lifecycle_artifact_invalid" ? "The lifecycle artifact is invalid." : err.detail.reason == "lifecycle_root_undeclared" ? "The lifecycle artifact names the root `" + err.detail.root + "`, which the manifest does not declare." : "The lifecycle artifact records the host `" + err.detail.recorded + "`, but the manifest claims `" + err.detail.host + "`." }} Regenerate the artifact.
::end-block

::block when="err.detail.reason == 'catalog_invalid' || err.detail.reason == 'facts_invalid'"
The {{ err.detail.reason == "catalog_invalid" ? "expression catalog" : "function facts artifact" }} is invalid.
::end-block

::block when="err.detail.reason == 'functions_incomplete'"
These expression functions are incomplete:

::map err.detail.functions
- `{{ i }}`
::end-map
::end-block

Fix the host's manifest or bundle at the location below; the rest of its registrations still load.

::code {{ err.location }}

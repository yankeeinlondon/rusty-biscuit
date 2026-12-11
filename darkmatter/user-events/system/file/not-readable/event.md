---
title: '{{ err.detail.stream ? (err.detail.reason == "document_input_read" ? "Standard Input Could Not Be Read" : "Approval Answer Could Not Be Read") : err.detail.path ? "File Could Not Be Read: " + err.detail.path : err.detail.reference ? "File Could Not Be Read: " + err.detail.reference : "File Could Not Be Read" }}'
severity: error
detail-usage:
    certain: lifecycle
    failure: report
    schema_path: report
    validation_problems[].code: lifecycle
    validation_problems[].via: lifecycle
    validation_problems[].origin: lifecycle
    validation_problems[].schema_path: report
    validation_problems[].location.file: report
    validation_problems[].location.line: report
    validation_problems[].location.column: report
    validation_problems[].location.section: report
    validation_problems[].arm_index: report
    validation_problems[].description: report
    validation_problems[].validator_message: report
    validation_problems[].replacement: report
    validation_problems[].offending_properties: report
    validation_problems[].suggestions: report
    validation_problems[].reference: report
    validation_problems[].failure: report
    validation_problems[].minimum_items: report
    validation_problems[].minimum: report
    validation_problems[].pattern: report
    validation_problems[].missing_key: report
    validation_problems[].union_type_mismatch: report
    validation_problems[].union_rules[].arm: report
    validation_problems[].union_rules[].kind: report
    validation_problems[].union_rules[].expected_type: report
    validation_problems[].union_rules[].minimum: report
    validation_problems[].union_rules[].pattern: report
    validation_problems[].schema_default.path: report
    validation_problems[].schema_default.schema_location: report
    validation_problems[].schema_default.schema_file: report
    validation_problems[].keyword.expected: report
    validation_problems[].keyword.found: report
    validation_problems[].keyword.name: report
    validation_problems[].keyword.arm: report
    validation_problems[].keyword.actual_type: report
    validation_problems[].keyword.construct: report
    validation_problems[].keyword.inner: report
    validation_problems[].keyword.type_name: report
    validation_problems[].keyword.option: report
    validation_problems[].keyword.other: report
    validation_problems[].keyword.count: report
    validation_problems[].keyword.limit: report
    validation_problems[].keyword.position: report
    validation_problems[].keyword.rule: report
    validation_problems[].keyword.allowed: report
    validation_problems[].keyword.grammar: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(effect_read, edit_io, edited_file_missing, file_load, file_links_tree, policy_io, unreadable, committed_tree_unreadable, committed_entry_not_a_file, no_home_directory, not_in_repository, target_unreadable, manifest_unreadable, invalid_reference, unreadable_target, broken_path, invalid_file_reference, document_argument, probe_failed, cwd_unavailable, repository_discovery_failed, style_file_read, document_input_read, document_unopened, config_init_read, io_error, config_read, database_failed, launch_directory_unreadable, launch_repository_unreadable, permission_denied_read, io_read_failed, io_permission_denied, system_prompt_file) -> which read failed, as a token a lifecycle handler can match
        operation: string -> the file operation that failed, such as `read`, `inspect`, or `probe`
        path: string -> the file that could not be read
        stream: enum(stdin, stderr) -> the standard stream an approval answer or a piped document was read from
        io_kind: string -> the operating system's error kind, as a snake_case token such as `permission_denied`
        os_error: string -> the operating system's own message, quoted
        database_error: string -> SQLite's own message about the database, quoted
        git_error: string -> Git's own message about the repository it could not read, quoted
        reference: string -> the reference that names the file, as written
        construct: string -> the construct that wrote the reference
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote, invalid_syntax, missing_context, no_match, unsupported_remote, permission_io) -> the resolver's class of failure
        consequence: enum(dropped) -> what the run did with the optional property that named the file
        stage: enum(pre_validation, composition, post_shell_expansion) -> the point in the run where the optional value was discarded
        pointer: string -> for a discarded optional value, the JSON pointer of the member that names the file
        real_run: enum(refuses_permission, refuses_file) -> what a real run does about this refusal, reported by a dry run
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config) -> where the reference came from
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        property: string -> the property, configuration pointer, or manifest member that names the file
        name: string -> the label of the host registration the manifest belongs to
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration could not be read
        target: string -> the file a `permissions` reference resolved to
        directive: string -> the directive that read the file
        schema_path: string -> where the failing rule sits in the compiled schema
        validation_problems: >-
            { code: enum(parameters/invalid-type, parameters/invalid-value, parameters/malformed-path, parameters/missing-file, parameters/missing, parameters/removed, parameters/unknown, schema/malformed, system/file/not-readable; required), reason: enum(missing_required, type_mismatch, constraint_violation, kind_check, unknown_key, near_miss_key, removed_key, invalid_file_reference, default_preparation_failed; required),
            property: string(required), via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config), origin: enum(author, caller, provider, environment, internal),
            schema_path: string, location: { file: string(required), line: number(integer), column: number(integer), section: string },
            arm_index: number(integer), description: string, validator_message: string, replacement: string,
            keyword: { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) },
            offending_properties: string[], suggestions: string[], reference: string, failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote),
            minimum_items: number(integer), minimum: number, pattern: string, missing_key: string, union_type_mismatch: boolean,
            union_rules: { arm: number(integer; required), kind: enum(type, minimum, pattern; required),
            expected_type: string, minimum: number, pattern: string }[],
            schema_default: { path: string(required), schema_location: string(required), schema_file: string } }[]
            -> every problem the schema check found, in order, when it found more than one
        provider: string -> the provider that reported the failure
        provider_message: string -> the provider's own account of the failure, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/file/not-readable
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: effect_read
        operation: read
        path: notes/input.md
        io_kind: permission_denied
        os_error: 'Permission denied (os error 13)'
        certain: true
---

::block when="err.detail.stream && err.detail.reason == 'document_input_read'"
The document could not be read from {{ err.detail.stream }}. Pipe UTF-8 text to the command, or name a file instead.
::end-block

::block when="err.detail.stream && err.detail.reason != 'document_input_read'"
The approval prompt could not read an answer from {{ err.detail.stream }}, so the command was not approved. Run where the terminal can supply an answer, or approve the command ahead of the run in `permissions.shell-commands`.
::end-block

::block when="!err.detail.stream && err.detail.reference"
{{ err.detail.consequence == "dropped" && err.detail.pointer ? "`" + err.detail.pointer + "` names" : err.detail.property ? "`" + err.detail.property + "` names" : err.detail.construct ? "The " + err.detail.construct + " reference names" : err.detail.reason == "manifest_unreadable" ? "A host registration names" : "A reference names" }} `{{ err.detail.reference }}`{{ err.detail.target ? " (`" + err.detail.target + "`)" : "" }}, which could not be read.
::end-block

::block when="!err.detail.stream && !err.detail.reference"
{{ err.detail.reason == "launch_directory_unreadable" ? "The directory the command was run in" : err.detail.reason == "launch_repository_unreadable" ? (err.detail.path ? "The repository around `" + err.detail.path + "`" : "The repository around the launch directory") : err.detail.reason == "database_failed" ? "Claudine's database" : err.detail.path ? "`" + err.detail.path + "`" : err.detail.revision == "user" ? "The user configuration" : err.detail.revision ? "The repository configuration" : err.detail.reason == "config_read" ? "A configuration file" : "A file" }} could not be read{{ err.detail.operation && err.detail.operation != "read" && err.detail.reason != "launch_directory_unreadable" ? " (the " + err.detail.operation + " step failed)" : "" }}.
::end-block

::block when="err.detail.reason == 'edited_file_missing'"
It was deleted while it was open in the editor, so the edited content is lost. Run the edit again and keep the file in place.
::end-block

::block when="err.detail.reason == 'probe_failed' || err.detail.reason == 'cwd_unavailable' || err.detail.reason == 'repository_discovery_failed'"
The link could not be checked for a portable spelling{{ err.detail.path ? " because `" + err.detail.path + "` could not be inspected" : "" }}, so it was left exactly as written.
::end-block

::block when="err.detail.reason == 'committed_tree_unreadable' || err.detail.reason == 'committed_entry_not_a_file'"
The repository configuration is read from the commit at `HEAD`, and {{ err.detail.reason == "committed_entry_not_a_file" ? "it is committed as something other than a file" : "that commit's tree could not be read" }}.
::end-block

::block when="err.detail.reason == 'no_home_directory' || err.detail.reason == 'not_in_repository'"
{{ err.detail.reason == "no_home_directory" ? "There is no home directory to read it from." : "The launch directory is not inside a repository." }}
::end-block

::block when="err.detail.reason == 'manifest_unreadable' && err.detail.name"
The manifest belongs to the host registration `{{ err.detail.name }}`, which was not loaded.
::end-block

::block when="err.detail.consequence == 'dropped' && err.detail.pointer"
`{{ err.detail.property }}`, the property that holds it, is optional, so it was left unset and the run continued.
::end-block

::block when="err.detail.consequence == 'dropped' && !err.detail.pointer"
The property is optional, so it was left unset and the run continued.
::end-block

::block when="err.detail.stage"
It was discarded {{ err.detail.stage == "pre_validation" ? "when the launch checked the document against its schema" : err.detail.stage == "composition" ? "while the document was composed" : "after the document's shell commands ran" }}.
::end-block

::block when="err.detail.directive"
The `::{{ err.detail.directive }}` directive reads it.
::end-block

::block when="err.detail.via"
The reference comes from {{ err.detail.via == "caller" ? "the caller" : err.detail.via == "frontmatter" ? "the document's frontmatter" : err.detail.via == "schema-default" ? "the schema default" : err.detail.via }}.
::end-block

::block when="err.detail.os_error"
The operating system reported: `{{ err.detail.os_error }}`
::end-block

::block when="err.detail.database_error"
SQLite reported: `{{ err.detail.database_error }}`
::end-block

::block when="err.detail.git_error"
Git reported: `{{ err.detail.git_error }}`
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.validation_problems"
The same check found these problems:

::map err.detail.validation_problems
- `{{ i.property }}`: {{ i.reason == "missing_required" ? "required, and has no value" : i.reason == "type_mismatch" ? "has the wrong type" : i.reason == "unknown_key" || i.reason == "near_miss_key" ? "is not a declared property" : i.reason == "removed_key" ? "was removed" : i.reason == "invalid_file_reference" ? "names a file that cannot be used" : i.reason == "default_preparation_failed" ? "has a schema default that could not be prepared" : "has a value its rule refuses" }}
::end-map
::end-block

::block when="err.detail.reason == 'launch_directory_unreadable' || err.detail.reason == 'launch_repository_unreadable' || err.detail.reason == 'database_failed'"
{{ err.detail.reason == "launch_directory_unreadable" ? "Run the command from a directory that exists and can be read." : err.detail.reason == "launch_repository_unreadable" ? "Check that the repository's `.git` folder can be read by this user, then run again." : "Check that the database file under `~/.claudine` can be read and written by this user, then run again." }}
::end-block

::block when="!err.detail.stream && err.detail.reason != 'edited_file_missing' && err.detail.reason != 'no_home_directory' && err.detail.reason != 'not_in_repository' && err.detail.reason != 'launch_directory_unreadable' && err.detail.reason != 'launch_repository_unreadable' && err.detail.reason != 'database_failed'"
{{ err.detail.io_kind == "permission_denied" || err.detail.reason == "permission_denied_read" || err.detail.reason == "io_permission_denied" ? "Grant this user read permission on the file, then run again." : "Check that the file exists, is a regular file, and can be read by this user." }}
::end-block

::code {{ err.location }}

::block when="err.detail.setter_argument"
The setter was written as `{{ err.detail.setter_argument }}`.
::end-block

::block when="err.detail.real_run"
This is a dry run: {{ err.detail.real_run == "refuses_permission" ? "a real run refuses every read and command that needs the permission" : "a real run refuses this configuration before it starts" }}.
::end-block

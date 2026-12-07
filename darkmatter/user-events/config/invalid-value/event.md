---
title: '{{ err.detail.reason == "unknown_setting" || err.detail.reason == "unknown_nested_setting" ? "Unknown Configuration Setting: " + err.detail.name : err.detail.reason == "no_home_directory" || err.detail.reason == "not_in_repository" ? "Configuration Location Unavailable" : err.detail.reason == "mcp_server_not_found" || err.detail.reason == "mcp_alias_conflict" || err.detail.reason == "mcp_ambiguous_match" || err.detail.reason == "mcp_import_conflict" ? "Invalid MCP Catalog Request" : err.detail.consequence ? "Invalid Link Configuration" : "Invalid Configuration Value" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_setting, unknown_nested_setting, schema_violation, permissions_not_mapping_or_reference, empty_pattern, invalid_glob, not_a_file_reference, absolute_pattern, search_or_remote_root, home_in_repository, undeclared_portable_variable, leaves_repository, expansion_failed, expands_outside_repository, remote_registration, combined_patterns_invalid, default_is_reference, legacy_migration, retired_guardrails, unregistrable_manifest, register_not_a_list, uneditable_path, target_invalid_block, no_home_directory, not_in_repository, context_with_cwd, context_with_base_dir, relative_directory, base_dir_not_repository_root, cwd_outside_base_dir, invalid_context, invalid_filter, invalid_portable_variable_name, invalid_setting, config_validation, config_invalid, date_parse, invalid_date_range, protect_policy_invalid, protect_enforcement_mapping, policy_backend_unavailable, policy_source_discovery, policy_ambiguous_context, mcp_server_not_found, mcp_alias_conflict, mcp_ambiguous_match, mcp_import_conflict, shell_permissions_invalid, loop_max_iterations_zero, loop_max_iterations_not_integer; required) -> the check that refused the value
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration holds the value
        property: string -> the JSON pointer of the refused value
        name: string -> the setting, variable, or MCP server the refusal names
        value: string -> the value as written
        expanded: string -> the pattern after its variables were expanded
        failure: enum(syntax, recursive_prefix, remote_prefix, malformed_prefix) -> which rule of the glob grammar an `invalid_glob` pattern broke
        glob_error: string -> the glob compiler's own message, quoted
        rule: enum(missing_required, type_mismatch, constraint_violation, kind_check, unknown_key, near_miss_key, removed_key, invalid_file_reference, no_form_matches, exclusive_settings, requires_one_of, flat_entry, schema_unprepared, unreadable, conversion_interrupted, backup_conflict, not_convertible, write_failed, readback_mismatch, cleanup_failed, typed_read, edit_refused, existing_not_utf8, existing_not_json, existing_not_object, exit_scope_unknown_agent, exit_patterns_empty, messenger_name_blank, messenger_active_blank, messenger_active_unknown, messenger_field_blank, messenger_webhook_env_blank, messenger_webhook_invalid, command_missing, command_not_on_path, shebang_empty, shebang_interpreter_missing, shebang_interpreter_not_on_path, script_interpreter_missing, env_switch_invalid, protect_allow_paths_unsupported, protect_write_path_surface, unknown_sound_effect, sql_identifier_empty, sql_identifier_invalid, session_not_found, stored_provider_unknown, stored_event_unknown, policy_source_without_path, policy_path_unavailable, policy_target_undetermined) -> which rule an `invalid_setting` value or file broke, or which check a `config_validation` or policy refusal failed
        actual_type: enum(null, boolean, number, string, array, object) -> the JSON type of the value as written
        minimum: string -> the smallest number the setting accepts
        minimum_items: number -> the fewest entries the setting accepts
        pattern: string -> the pattern the setting's text must match
        missing_key: string -> the required setting that is absent
        replacement: string -> what the schema says to write in place of a removed setting
        entry_kind: string -> the key a flat action or route nests its settings under in the keyed form
        os_error: string -> the operating system's own message, quoted
        path: string -> the other file a failed conversion of the legacy `config.json` involves
        validator_message: string -> the schema validator's own message, quoted
        parser_message: string -> the date parser's or the configuration reader's own message, quoted
        reference: string -> the `permissions` reference, or the link destination, as written
        target: string -> the file the `permissions` reference resolved to
        consequence: enum(preserved, ignored) -> what composition did with the link or setting instead
        provider: string -> the provider whose settings were involved
        from: string -> the start of the requested date range
        to: string -> the end of the requested date range
        other: string -> the MCP server that already owns the alias, or the second setting of a pair
        candidates: string[] -> the MCP servers the query matched
        providers: string[] -> the providers that define the server differently
        real_run: enum(refuses_permission, refuses_file) -> what a real run does about this refusal, reported by a dry run
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: config/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: absolute_pattern
        revision: repository_worktree
        property: /permissions/file-read/0
        value: /etc/passwd
        certain: true
---

::block when="err.detail.reason == 'unknown_setting' || err.detail.reason == 'unknown_nested_setting'"
`{{ err.detail.name }}` is not a setting {{ err.detail.reason == "unknown_setting" ? "of this configuration" : "here" }}. Check its spelling, or remove it.
::end-block

::block when="err.detail.reason == 'schema_violation'"
The value{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} does not match the configuration schema. The validator reported: `{{ err.detail.validator_message }}`.
::end-block

::block when="err.detail.reason == 'permissions_not_mapping_or_reference'"
`permissions` must be either a mapping of permission settings or the path of a file that holds one.
::end-block

::block when="err.detail.reason == 'empty_pattern'"
A `file-read` entry is empty. Write the pattern of the files it allows, or remove the entry.
::end-block

::block when="err.detail.reason == 'invalid_glob'"
The pattern `{{ err.detail.value }}` is not a valid glob: {{ err.detail.failure == "syntax" ? "the glob compiler reported `" + err.detail.glob_error + "`. Correct the glob syntax" : err.detail.failure == "recursive_prefix" ? "it starts with the recursive `%` modifier, and a glob already searches every directory below its start. Remove the `%`" : err.detail.failure == "remote_prefix" ? "it is a URL, and a `file-read` pattern names local files. Write a local path" : "its prefix is not one a file reference accepts. Start it with a relative path, `&`, `^`, `~/`, or a `{{VAR}}` variable" }}.
::end-block

::block when="err.detail.reason == 'expansion_failed'"
The pattern `{{ err.detail.value }}` cannot be expanded{{ err.detail.name ? ": the environment variable `" + err.detail.name + "` is not set. Set it, or write the path it stands for" : ". Check the variables it names" }}.
::end-block

::block when="err.detail.reason == 'not_a_file_reference' || err.detail.reason == 'absolute_pattern' || err.detail.reason == 'search_or_remote_root' || err.detail.reason == 'home_in_repository' || err.detail.reason == 'leaves_repository' || err.detail.reason == 'expands_outside_repository'"
The pattern `{{ err.detail.value }}` {{ err.detail.reason == "not_a_file_reference" ? "is not a file reference" : err.detail.reason == "absolute_pattern" ? "is an absolute path; a repository configuration may only name files relative to the repository" : err.detail.reason == "search_or_remote_root" ? "starts from a search or a URL; a `file-read` pattern must start from a directory" : err.detail.reason == "home_in_repository" ? "starts from the home directory; a repository configuration may only name files inside the repository" : err.detail.reason == "leaves_repository" ? "climbs out of the repository" : "expands to `" + err.detail.expanded + "`, which lies outside the repository" }}. Correct the pattern, or move it to the user configuration.
::end-block

::block when="err.detail.reason == 'undeclared_portable_variable'"
The pattern uses the portable variable `{{ err.detail.name }}`, which is not declared. Declare it, or write the path it stands for.
::end-block

::block when="err.detail.reason == 'remote_registration' || err.detail.reason == 'unregistrable_manifest'"
`{{ err.detail.value }}` cannot be registered: {{ err.detail.reason == "remote_registration" ? "a host registration must be a local file, not a URL" : "it does not name a host manifest that can be registered" }}.
::end-block

::block when="err.detail.reason == 'register_not_a_list'"
`register` is not a list, so no host can be added to it. Write `register` as a list of manifest paths.
::end-block

::block when="err.detail.reason == 'combined_patterns_invalid'"
The `file-read` patterns of every configuration layer, taken together, do not form a valid set. Review the patterns each layer adds.
::end-block

::block when="err.detail.reason == 'default_is_reference'"
The default configuration names its `permissions` by reference, which the default may not do. Write the block inline.
::end-block

::block when="err.detail.reason == 'retired_guardrails'"
The inline guardrails file still contains retired response-harvesting instructions. Rewrite it to tell the agent to edit the document directly, naming it with the `document_path` placeholder. Claudine kept the customization and continued this run.
::end-block

::block when="err.detail.reason == 'legacy_migration'"
The configuration still uses a retired form that cannot be migrated automatically. Rewrite it in the current form.
::end-block

::block when="err.detail.reason == 'uneditable_path'"
The setting{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} cannot be addressed for editing. Edit the file by hand.
::end-block

::block when="err.detail.reason == 'target_invalid_block'"
The `permissions` reference `{{ err.detail.reference }}` names `{{ err.detail.target }}`, whose `permissions` block is invalid. Fix that file, or point `permissions` at another file{{ err.detail.revision == "user" && err.app == "md" ? ", or run `md init --inline` to write the block back inline" : "" }}.
::end-block

::block when="err.detail.revision == 'repository_head'"
This value is read from the commit at `HEAD`, so commit the correction too: a change only in the working copy leaves it broken.
::end-block

::block when="err.detail.reason == 'no_home_directory'"
No home directory can be found, so there is no user configuration to write. Set `HOME` and retry.
::end-block

::block when="err.detail.reason == 'not_in_repository'"
The launch directory is not inside a repository, so there is no repository configuration to write. Run the command inside a repository.
::end-block

::block when="err.detail.reason == 'context_with_cwd' || err.detail.reason == 'context_with_base_dir' || err.detail.reason == 'relative_directory' || err.detail.reason == 'base_dir_not_repository_root' || err.detail.reason == 'cwd_outside_base_dir' || err.detail.reason == 'invalid_context' || err.detail.reason == 'invalid_filter'"
The link `{{ err.detail.reference }}` was {{ err.detail.consequence }} as written because the portable-link settings are invalid: {{ err.detail.reason == "context_with_cwd" ? "a resolution context was combined with a working directory" : err.detail.reason == "context_with_base_dir" ? "a resolution context was combined with a base directory" : err.detail.reason == "relative_directory" ? "a directory is not an absolute path" : err.detail.reason == "base_dir_not_repository_root" ? "the base directory is inside a repository but is not its root" : err.detail.reason == "cwd_outside_base_dir" ? "the working directory lies outside the base directory" : err.detail.reason == "invalid_context" ? "the resolution context is invalid" : "a portability filter has invalid syntax" }}.
::end-block

::block when="err.detail.reason == 'invalid_portable_variable_name'"
`{{ err.detail.name }}` is not a valid portable variable name (only `A`–`Z`, `0`–`9`, and `_`), so it was {{ err.detail.consequence }}.
::end-block

::block when="(err.detail.reason == 'invalid_setting' && !err.detail.rule) || err.detail.reason == 'config_invalid'"
{{ err.detail.property ? "The setting at `" + err.detail.property + "`" : "The configuration" }} holds a value {{ err.app == "claudine" ? "Claudine" : "this tool" }} cannot accept. Correct it at the location below.
::end-block

::block when="err.detail.rule == 'type_mismatch' || err.detail.rule == 'no_form_matches' || err.detail.rule == 'kind_check' || err.detail.rule == 'invalid_file_reference'"
{{ err.detail.property ? "The setting at `" + err.detail.property + "`" : "The configuration" }} is {{ err.detail.actual_type == "null" ? "null" : err.detail.actual_type == "object" || err.detail.actual_type == "array" ? "an " + err.detail.actual_type : err.detail.actual_type ? "a " + err.detail.actual_type : "a value" }}{{ err.detail.value ? " (`" + err.detail.value + "`)" : "" }}, {{ err.detail.rule == "no_form_matches" ? "which fits none of the forms this setting accepts. Rewrite it in one of the forms the setting documents" : "which is not the type this setting takes." + (err.detail.validator_message ? " The schema validator reported: `" + err.detail.validator_message + "`." : "") + " Write a value of the required type" }}.
::end-block

::block when="err.detail.rule == 'constraint_violation'"
{{ err.detail.property ? "The setting at `" + err.detail.property + "`" : "The configuration" }}{{ err.detail.value ? " is `" + err.detail.value + "`, which" : "" }} {{ err.detail.minimum ? "is below the minimum of " + err.detail.minimum + ". Write a number of at least " + err.detail.minimum : err.detail.minimum_items ? "has fewer than the " + err.detail.minimum_items + " entries the setting needs. Add entries" : err.detail.pattern ? "does not match the pattern `" + err.detail.pattern + "`. Write text that matches it" : "breaks a rule of the setting. The schema validator reported: `" + err.detail.validator_message + "`. Change the value to satisfy it" }}.
::end-block

::block when="err.detail.rule == 'missing_required'"
{{ err.detail.property ? "The setting at `" + err.detail.property + "`" : "The configuration" }} lacks a required setting{{ err.detail.missing_key ? ", `" + err.detail.missing_key + "`" : "" }}. Add it.
::end-block

::block when="err.detail.rule == 'removed_key' || err.detail.rule == 'unknown_key' || err.detail.rule == 'near_miss_key'"
{{ err.detail.property ? "The setting at `" + err.detail.property + "`" : "A setting" }} is {{ err.detail.rule == "removed_key" ? "no longer a setting" : "not a setting here" }}.{{ err.detail.replacement ? " The schema says: " + err.detail.replacement + "." : "" }} Remove it, or correct its spelling.
::end-block

::block when="err.detail.rule == 'exclusive_settings' || err.detail.rule == 'requires_one_of'"
{{ err.detail.property ? "The entry at `" + err.detail.property + "`" : "The configuration" }} {{ err.detail.rule == "exclusive_settings" ? "writes both `" + err.detail.name + "` and `" + err.detail.other + "`, which may not be written together. Keep only one of them" : "writes neither `" + err.detail.name + "` nor `" + err.detail.other + "`. Add one of them" }}.
::end-block

::block when="err.detail.rule == 'flat_entry'"
The entry at `{{ err.detail.property }}` is written in the retired flat form. Nest its settings under the key `{{ err.detail.entry_kind }}` instead of naming the kind in a `type` or `provider` setting.
::end-block

::block when="err.detail.rule == 'schema_unprepared'"
The configuration cannot be judged because the configuration schema itself failed to load. The file is not at fault; reinstall or update {{ err.app == "claudine" ? "Claudine" : "this tool" }}.
::end-block

::block when="err.detail.rule == 'unreadable'"
The configuration file cannot be read. The operating system reported: `{{ err.detail.os_error }}`. Check that the file exists as a regular file and that you may read it.
::end-block

::block when="err.detail.rule == 'conversion_interrupted' || err.detail.rule == 'backup_conflict' || err.detail.rule == 'not_convertible' || err.detail.rule == 'write_failed' || err.detail.rule == 'readback_mismatch' || err.detail.rule == 'cleanup_failed'"
The legacy `config.json` was not converted to `config.yaml`: {{ err.detail.rule == "conversion_interrupted" ? "an earlier conversion was interrupted and cannot be finished. Once `config.yaml` holds your settings, remove the receipt `" + err.detail.path + "`" : err.detail.rule == "backup_conflict" ? "the backup file below already exists with other content, so `" + err.detail.path + "` was left as it is. Move the backup file away and run again" : err.detail.rule == "not_convertible" ? "it holds a value that cannot be written as YAML. Rewrite or remove that value and run again" : err.detail.rule == "write_failed" ? "`" + err.detail.path + "` could not be written, and nothing was changed. Check that its folder is writable and run again" : err.detail.rule == "readback_mismatch" ? "the written file does not read back as `" + err.detail.path + "`, which is kept. Compare the two files and correct `config.yaml` by hand" : "`" + err.detail.path + "` was written, but the legacy file could not be moved. Remove the legacy file by hand" }}.
::end-block

::block when="err.detail.rule == 'typed_read'"
The configuration passed its schema but could not be read into Claudine's settings. The reader reported: `{{ err.detail.parser_message }}`. The file is not at fault; update Claudine.
::end-block

::block when="err.detail.rule == 'edit_refused'"
The edited configuration was refused by the check that runs before it is saved, so the file was not changed. Correct the edit and save again.
::end-block

::block when="err.detail.rule == 'existing_not_utf8'"
The existing `{{ err.detail.name }}` is not UTF-8 text, so Claudine will not rewrite it. Repair or remove the file.
::end-block

::block when="err.detail.rule == 'existing_not_json'"
The existing `{{ err.detail.name }}` is not valid JSON, so Claudine will not rewrite it. Repair or remove the file.
::end-block

::block when="err.detail.rule == 'existing_not_object'"
The existing `{{ err.detail.name }}` does not hold a JSON object, so Claudine will not rewrite it. Make its root an object, or remove the file.
::end-block

::block when="err.detail.rule == 'exit_scope_unknown_agent'"
The exit-expression scope `{{ err.detail.value }}` names the agent `{{ err.detail.name }}`, which Claudine does not know. Use the name of a supported agent.
::end-block

::block when="err.detail.rule == 'exit_patterns_empty'"
An exit-expression entry has an empty `patterns` list. Give it at least one pattern, or remove the entry.
::end-block

::block when="err.detail.rule == 'messenger_name_blank'"
A messenger configuration has a blank name. Give every configuration a name.
::end-block

::block when="err.detail.rule == 'messenger_active_blank'"
The active messenger configuration is blank. Name one of the configurations, or remove the setting.
::end-block

::block when="err.detail.rule == 'messenger_active_unknown'"
The active messenger configuration `{{ err.detail.name }}` is not among the configurations. Name one that exists, or add it.
::end-block

::block when="err.detail.rule == 'messenger_field_blank'"
The messenger configuration `{{ err.detail.name }}` has a blank `{{ err.detail.value }}`. Give it a value.
::end-block

::block when="err.detail.rule == 'messenger_webhook_env_blank'"
The messenger configuration `{{ err.detail.name }}` sets no `webhook_url` and its `webhook_url_env` is blank. Set one of them.
::end-block

::block when="err.detail.rule == 'messenger_webhook_invalid' && err.detail.value == 'discord'"
The `webhook_url` of the messenger configuration `{{ err.detail.name }}` is not a Discord webhook URL. Copy the webhook URL from Discord.
::end-block

::block when="err.detail.rule == 'messenger_webhook_invalid' && err.detail.value == 'slack'"
The `webhook_url` of the messenger configuration `{{ err.detail.name }}` is not a Slack webhook URL. Copy the webhook URL from Slack.
::end-block

::block when="err.detail.rule == 'command_missing'"
No program exists at `{{ err.detail.value }}`. Correct the path, or install the program.
::end-block

::block when="err.detail.rule == 'command_not_on_path'"
The command `{{ err.detail.value }}` is not on `PATH`. Install it, or write its full path.
::end-block

::block when="err.detail.rule == 'shebang_empty'"
The script `{{ err.detail.value }}` has an empty `#!` line. Name its interpreter there.
::end-block

::block when="err.detail.rule == 'shebang_interpreter_missing'"
The script `{{ err.detail.value }}` names the interpreter `{{ err.detail.name }}`, which does not exist. Install it, or correct the script's `#!` line.
::end-block

::block when="err.detail.rule == 'shebang_interpreter_not_on_path'"
The script `{{ err.detail.value }}` names the interpreter `{{ err.detail.name }}`, which is not on `PATH`. Install it, or correct the script's `#!` line.
::end-block

::block when="err.detail.rule == 'script_interpreter_missing'"
No interpreter was found for the script `{{ err.detail.value }}`. Install `bun` or `node`.
::end-block

::block when="err.detail.rule == 'env_switch_invalid' && err.detail.value"
The environment variable `{{ err.detail.name }}` is `{{ err.detail.value }}`, which is not an on/off value.
::end-block

::block when="err.detail.rule == 'env_switch_invalid' && !err.detail.value"
The environment variable `{{ err.detail.name }}` is empty or is not Unicode text, so it is not an on/off value.
::end-block

::block when="err.detail.rule == 'env_switch_invalid'"
Set it to `true`/`false`, `1`/`0`, `yes`/`no`, or `on`/`off`, or unset it to use the configured setting.
::end-block

::block when="err.detail.rule == 'protect_allow_paths_unsupported'"
The protect group `{{ err.detail.name }}` does not take `allow_paths`. Remove `allow_paths` from that group.
::end-block

::block when="err.detail.rule == 'protect_write_path_surface'"
A custom protect pattern uses the surface `write_path`, which custom patterns do not support. Choose another surface.
::end-block

::block when="err.detail.rule == 'unknown_sound_effect'"
`{{ err.detail.name }}` names the sound effect `{{ err.detail.value }}`, which does not exist. Use the name of a built-in sound effect.
::end-block

::block when="err.detail.rule == 'sql_identifier_empty'"
A reporting query was given an empty {{ err.detail.name }} name. Name the {{ err.detail.name }}.
::end-block

::block when="err.detail.rule == 'sql_identifier_invalid'"
The reporting {{ err.detail.name }} name `{{ err.detail.value }}` has characters other than letters, digits, and `_`. Use only those.
::end-block

::block when="err.detail.rule == 'session_not_found'"
No recorded session matches `{{ err.detail.value }}`. List the sessions to see their identifiers.
::end-block

::block when="err.detail.rule == 'stored_provider_unknown'"
The reporting database names the provider `{{ err.detail.value }}`, which this version of Claudine does not know. Update Claudine, or rebuild the reporting database.
::end-block

::block when="err.detail.rule == 'stored_event_unknown'"
The reporting database names the event `{{ err.detail.value }}`, which this version of Claudine does not know. Update Claudine, or rebuild the reporting database.
::end-block

::block when="err.detail.reason == 'date_parse' || err.detail.reason == 'invalid_date_range'"
{{ err.detail.reason == "date_parse" ? "A date cannot be read. The date parser reported: `" + err.detail.parser_message + "`." : "The date range from `" + err.detail.from + "` to `" + err.detail.to + "` ends before it starts." }} Correct the dates.
::end-block

::block when="err.detail.reason == 'protect_policy_invalid'"
The protect policy is invalid. Review the protect rules.
::end-block

::block when="err.detail.reason == 'protect_enforcement_mapping'"
The protect policy cannot be expressed in the provider's own enforcement settings. Review the protect rules.
::end-block

::block when="err.detail.reason == 'policy_backend_unavailable'"
No policy backend exists for {{ err.detail.provider }}. Choose a supported provider.
::end-block

::block when="err.detail.reason == 'policy_source_discovery'"
The {{ err.detail.provider }} settings source `{{ err.detail.name }}` has no file path, so its policy cannot be read. Choose a scope whose settings file exists.
::end-block

::block when="err.detail.reason == 'policy_ambiguous_context' && err.detail.rule == 'policy_path_unavailable'"
The location of the {{ err.detail.provider }} {{ err.detail.value == "user_config" ? "user configuration file" : err.detail.value == "user_settings" ? "user settings file" : err.detail.value == "repository_config" ? "repository configuration file" : err.detail.value == "repository_settings" ? "repository settings file" : err.detail.value == "user_policy" ? "user policy file" : err.detail.value == "repository_policy" ? "repository policy file" : "local override file" }} cannot be determined here, so the policy change has no target. Run the command where that scope exists, such as inside a repository, or choose another scope.
::end-block

::block when="err.detail.reason == 'policy_ambiguous_context' && err.detail.rule == 'policy_target_undetermined'"
No {{ err.detail.provider }} {{ err.detail.value == "policy" ? "policy" : "settings" }} file could be chosen as the target of the policy change. Name the scope to change.
::end-block

::block when="err.detail.reason == 'mcp_server_not_found'"
No MCP server named `{{ err.detail.name }}` is in the catalog. List the catalog to see the names it holds.
::end-block

::block when="err.detail.reason == 'mcp_alias_conflict'"
The alias `{{ err.detail.name }}` already belongs to `{{ err.detail.other }}`. Choose another alias.
::end-block

::block when="err.detail.reason == 'mcp_ambiguous_match'"
`{{ err.detail.name }}` matches more than one MCP server:

::map err.detail.candidates
- `{{ i }}`
::end-map

Name the server exactly.
::end-block

::block when="err.detail.reason == 'mcp_import_conflict'"
The MCP server `{{ err.detail.name }}` is defined differently by these providers:

::map err.detail.providers
- {{ i }}
::end-map

Import it from one provider, or reconcile the definitions first.
::end-block

::block when="err.detail.reason == 'shell_permissions_invalid'"
The shell permissions in the configuration are invalid, so no shell command can be approved. Correct the `shell-commands` rules.
::end-block

::block when="err.detail.reason == 'loop_max_iterations_zero' || err.detail.reason == 'loop_max_iterations_not_integer'"
`{{ err.detail.name }}` is set to `{{ err.detail.value }}`, which {{ err.detail.reason == "loop_max_iterations_zero" ? "is zero" : "is not a whole number" }}; it must be a positive integer. Correct the variable, or unset it to use the document's own cap.
::end-block

::block when="err.detail.real_run"
This is a dry run: {{ err.detail.real_run == "refuses_permission" ? "a real run refuses every read and command that needs the permission" : "a real run refuses this configuration before it starts" }}.
::end-block

::code {{ err.location }}

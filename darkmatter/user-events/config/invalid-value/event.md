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
        validator_message: string -> the schema validator's own message, quoted
        parser_message: string -> the date parser's own message, quoted
        description: string -> Claudine's description of a refusal that has no typed facts yet, quoted
        reference: string -> the `permissions` reference, or the link destination, as written
        target: string -> the file the `permissions` reference resolved to
        consequence: enum(preserved, ignored) -> what composition did with the link or setting instead
        provider: string -> the provider whose settings were involved
        from: string -> the start of the requested date range
        to: string -> the end of the requested date range
        other: string -> the MCP server that already owns the alias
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

::block when="err.detail.reason == 'invalid_glob' || err.detail.reason == 'not_a_file_reference' || err.detail.reason == 'absolute_pattern' || err.detail.reason == 'search_or_remote_root' || err.detail.reason == 'home_in_repository' || err.detail.reason == 'leaves_repository' || err.detail.reason == 'expansion_failed' || err.detail.reason == 'expands_outside_repository'"
The pattern `{{ err.detail.value }}` {{ err.detail.reason == "invalid_glob" ? "is not a valid glob" : err.detail.reason == "not_a_file_reference" ? "is not a file reference" : err.detail.reason == "absolute_pattern" ? "is an absolute path; a repository configuration may only name files relative to the repository" : err.detail.reason == "search_or_remote_root" ? "starts from a search or a URL; a `file-read` pattern must start from a directory" : err.detail.reason == "home_in_repository" ? "starts from the home directory; a repository configuration may only name files inside the repository" : err.detail.reason == "leaves_repository" ? "climbs out of the repository" : err.detail.reason == "expansion_failed" ? "cannot be expanded" : "expands to `" + err.detail.expanded + "`, which lies outside the repository" }}. Correct the pattern, or move it to the user configuration.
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

::block when="err.detail.reason == 'invalid_setting' || err.detail.reason == 'config_invalid'"
{{ err.detail.property ? "The setting at `" + err.detail.property + "`" : "The configuration" }} holds a value {{ err.app == "claudine" ? "Claudine" : "this tool" }} cannot accept. Correct it at the location below.
::end-block

::block when="err.detail.reason == 'config_validation'"
The configuration was refused: {{ err.detail.description }}. Correct the setting it names.
::end-block

::block when="err.detail.reason == 'date_parse' || err.detail.reason == 'invalid_date_range'"
{{ err.detail.reason == "date_parse" ? "A date cannot be read. The date parser reported: `" + err.detail.parser_message + "`." : "The date range from `" + err.detail.from + "` to `" + err.detail.to + "` ends before it starts." }} Correct the dates.
::end-block

::block when="err.detail.reason == 'protect_policy_invalid' || err.detail.reason == 'protect_enforcement_mapping'"
{{ err.detail.reason == "protect_policy_invalid" ? "The protect policy is invalid" : "The protect policy cannot be expressed in the provider's own enforcement settings" }}: {{ err.detail.description }}. Review the protect rules.
::end-block

::block when="err.detail.reason == 'policy_backend_unavailable' || err.detail.reason == 'policy_source_discovery' || err.detail.reason == 'policy_ambiguous_context'"
{{ err.detail.reason == "policy_backend_unavailable" ? "No policy backend exists for " + err.detail.provider + "." : err.detail.reason == "policy_source_discovery" ? "The provider's settings files cannot be discovered: " + err.detail.description + "." : "More than one settings context applies, so the policy target is ambiguous: " + err.detail.description + "." }} Choose a supported provider or a single settings scope.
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

---
title: '{{ err.detail.reason == "target_missing" ? "Permissions Reference Names a Missing File" : err.detail.reason == "mcp_catalog_not_found" ? "MCP Catalog Is Missing" : "Configuration File Is Missing" }}'
severity: error
detail-usage:
    certain: lifecycle
    property: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(target_missing, config_not_found, mcp_catalog_not_found; required) -> the check that found a file missing
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration declares the reference
        property: string -> the JSON pointer of the setting that names the file
        reference: string -> the `permissions` reference as written
        target: string -> the file the reference resolved to
        file: string -> the configuration file Claudine was asked to read
        real_run: enum(refuses_permission, refuses_file) -> what a real run does about this refusal, reported by a dry run
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: config/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: target_missing
        revision: user
        property: /permissions
        reference: ./policy.yaml
        target: /home/dev/policy.yaml
        certain: true
---

::block when="err.detail.reason == 'target_missing'"
The `permissions` reference `{{ err.detail.reference }}` names `{{ err.detail.target }}`, which does not exist. Create that file with a `permissions` mapping, or point `permissions` at another file{{ err.detail.revision == "user" && err.app == "md" ? ", or run `md init --inline` to write the block back inline" : "" }}{{ err.detail.revision == "user" ? "" : ", or write the block inline in the repository configuration" }}.
::end-block

::block when="err.detail.reason == 'target_missing' && err.detail.revision == 'repository_head'"
This reference is declared in the commit at `HEAD`, so commit the correction too: a change only in the working copy leaves it broken.
::end-block

::block when="err.detail.reason == 'config_not_found'"
The configuration file `{{ err.detail.file }}` does not exist. Check the path, or create the file.
::end-block

::block when="err.detail.reason == 'mcp_catalog_not_found'"
No MCP catalog exists yet, so no server can be looked up in it. Add a server to the catalog first.
::end-block

::block when="err.detail.real_run"
This is a dry run: {{ err.detail.real_run == "refuses_permission" ? "a real run refuses every read and command that needs the permission" : "a real run refuses this configuration before it starts" }}.
::end-block

::code {{ err.location }}

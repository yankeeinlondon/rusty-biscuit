---
title: '{{ err.detail.reason == "host_conflict" ? "Two Manifests Claim One Host" : "Host Integration Names Conflict" }}'
severity: error
detail-usage:
    certain: lifecycle
    functions[].cause: lifecycle
    functions[].pointer: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(host_conflict, function_name_conflict, duplicate_name, functions_incomplete; required) -> the conflict that refused the registration
        reference: string -> the `register` entry as written
        name: string -> the display label of the refused member
        property: string -> the bundle member the conflict is about
        host: string -> the host both manifests claim
        manifests: string[] -> the other manifests that claim the host
        function: string -> the expression function name both catalogs claim, without letter case
        declared_name: string -> the name declared more than once
        functions: "{ name: string(required), cause: enum(artifact_absent, artifact_unreadable, artifact_malformed, unknown_format_version, stale_catalog, missing_entry, invalid_entry, name_conflict; required), pointer: string }[]"
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: integration/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: host_conflict
        reference: ./hosts/claude/host.yaml
        host: claude
        manifests:
            - vendor/claude/host.yaml
        certain: true
---

The host registration{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} conflicts with another declaration{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }}{{ err.detail.name ? " (`" + err.detail.name + "`)" : "" }}.

::block when="err.detail.reason == 'host_conflict'"
It claims the host `{{ err.detail.host }}`, which these manifests also claim with different content:

::map err.detail.manifests
- `{{ i }}`
::end-map

Neither manifest's triggers apply to Markdown documents. Each one's YAML kinds stay available, but a kind both define differently cannot be selected. Register only one of them.
::end-block

::block when="err.detail.reason == 'function_name_conflict'"
The expression function name `{{ err.detail.function }}` is already claimed by another catalog of this host. A host's catalogs share one namespace, compared without letter case; rename one of the functions.
::end-block

::block when="err.detail.reason == 'duplicate_name'"
The name `{{ err.detail.declared_name }}` is declared more than once. Names are unique within a registration; rename one of them.
::end-block

::block when="err.detail.reason == 'functions_incomplete'"
These expression functions are incomplete because two declarations of them conflict:

::map err.detail.functions
- `{{ i.name }}`
::end-map

Keep one declaration of each.
::end-block

::code {{ err.location }}

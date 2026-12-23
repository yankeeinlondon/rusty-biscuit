---
title: 'Approval Required for Transclusion{{ err.detail.reference ? ": " + err.detail.reference : err.detail.host ? ": " + err.detail.host : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(policy, remote_denied, remote_not_enabled, remote_needs_approval, url_execution_disabled, remote_not_local, invalid_reference, unresolved_target, host_not_allowed; required) -> why the remote read was refused, as a token a lifecycle handler can match
        reference: string -> the URL as written
        construct: string -> the construct that wrote the URL, such as `::file`
        name: string -> the function that read the URL
        expression: string -> the expression that made the call
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the call
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
        property: string -> the authored path that holds the expression, such as a frontmatter key
        directive: string -> the directive that names the target, such as `toc-linking`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, `unsupported-remote`
        targets: string[] -> every alternative the directive tried, in order
        host: string -> the host the read would contact
        permission: enum(network) -> the permission that governs the read, `network`
        operation: string -> the operation that was refused, such as `post`
        provider_message: string -> the HTTP client's own words, quoted
        remote_failure: enum(invalid_utf8, denied, approval_required, invalid_configuration, invalid_url, not_registered, runtime_unavailable) -> the verdict Darkmatter's remote runtime reached itself, when no provider reported the failure
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        certain: boolean -> whether the refusal is proven rather than inferred
example:
    code: transclude/not-approved/non-interactive
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: remote_needs_approval
        reference: https://example.com/guide.md
        host: example.com
        permission: network
        certain: true
---

::block when="err.detail.reference"
`{{ err.detail.reference }}`{{ err.detail.construct ? " in " + err.detail.construct : err.detail.directive ? " in ::" + err.detail.directive : err.detail.name ? " read by " + err.detail.name + "()" : "" }} was not fetched.
::end-block

::block when="!err.detail.reference"
The remote content{{ err.detail.construct ? " in " + err.detail.construct : err.detail.directive ? " in ::" + err.detail.directive : err.detail.name ? " read by " + err.detail.name + "()" : "" }} was not fetched.
::end-block

::block when="err.detail.reason == 'policy' || err.detail.reason == 'remote_denied' || err.detail.reason == 'host_not_allowed'"
The run's network policy does not allow {{ err.detail.host ? "the host " + err.detail.host : "this host" }}{{ err.detail.operation ? " for a " + err.detail.operation + " request" : "" }}. Add the host to the allowed hosts under `permissions.network`, or use a local copy of the file.
::end-block

::block when="err.detail.reason == 'remote_needs_approval' && err.detail.host"
The host `{{ err.detail.host }}` needs an approval, because `permissions.{{ err.detail.permission }}` is `ask`, and nothing could ask for it. Allow it for this run with `--allow host={{ err.detail.host }}`, or set `permissions.{{ err.detail.permission }}: allow`.
::end-block

::block when="err.detail.reason == 'remote_needs_approval' && !err.detail.host"
The host needs an approval, because `permissions.{{ err.detail.permission }}` is `ask`, and nothing could ask for it. Allow the host for this run with `--allow host=…`, or set `permissions.{{ err.detail.permission }}: allow`.
::end-block

::block when="err.detail.reason == 'remote_not_enabled' || err.detail.reason == 'url_execution_disabled' || err.detail.reason == 'remote_not_local' || err.detail.reason == 'invalid_reference'"
Remote content is not enabled for this run, so a URL cannot be read here. Enable remote reads for the run, or use a local copy of the file.
::end-block

::block when="err.detail.reason == 'unresolved_target'"
A remote target cannot be checked here; the resolver reported `{{ err.detail.failure }}` for:

::map err.detail.targets
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.provider_message"
The HTTP client reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.remote_failure"
{{ err.detail.remote_failure == 'invalid_utf8' ? "The response is not UTF-8 text, so it cannot be used. Point the reference at a text resource." : err.detail.remote_failure == 'denied' ? "The fetch policy does not allow that host. Allow the host for this run, or remove the reference." : err.detail.remote_failure == 'approval_required' ? "The `network` permission is `ask`, and a composition does not stop to ask. Allow the host for this run." : err.detail.remote_failure == 'invalid_configuration' ? "The `network` permission cannot be decided because the configuration is invalid. Correct the configuration problem reported with this run, then run again." : err.detail.remote_failure == 'invalid_url' ? "The URL does not parse. Correct it." : err.detail.remote_failure == 'not_registered' ? "Darkmatter scheduled no fetch for this URL, which is a defect in Darkmatter rather than in the document. Report it with the document that caused it." : "The remote runtime could not start its HTTP client on this machine. Check the system's network and TLS setup, then run again." }}
::end-block

::block when="err.detail.supplier"
The reference came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.expression && err.detail.via == 'frontmatter'"
The call is in `{{ err.detail.expression }}`, the value of `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'condition'"
The call is in the `when=` condition `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'body'"
The call is in `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.list"
The call is in the template of the list key `{{ err.detail.list.key }}`.
::end-block

::block when="err.detail.list.id"
The failing row is `{{ err.detail.list.id }}`.
::end-block

::block when="err.detail.list.row && !err.detail.list.id"
The failing row is number {{ err.detail.list.row }}.
::end-block

::code {{ err.location }}

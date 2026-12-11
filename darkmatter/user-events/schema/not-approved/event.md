---
title: 'Schema Read Not Approved{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(approval_failed, approval_required, denied, network_denied, slot_approval_required, slot_denied, slot_network_denied, remote_denied, remote_not_enabled, remote_needs_approval, schema_slot_failed; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the reference as written
        name: string -> the named type, kind, function, or trigger label involved
        expression: string -> the slot expression as written
        property: string -> the authored path of the failing declaration
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        remedy: enum(per_run_host, setting) -> what the composing program lets a reader do when `permissions.network` is `deny`
        certain: boolean -> whether the failure is proven rather than inferred
        grants_needed: "{ kind: enum(file, dir, url, url-any-query, site; required), target: string(required), scope: enum(once, persisted; required) }[]"
example:
    code: schema/not-approved/non-interactive
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: task.md
        line: 3
    detail:
        reason: approval_required
        name: load_data
        reference: data/states.yaml
        grants_needed:
            - kind: file
              target: data/states.yaml
              scope: once
        certain: true
---

::block when="err.detail.reason == 'approval_required' || err.detail.reason == 'slot_approval_required' || err.detail.reason == 'remote_needs_approval' || err.detail.reason == 'remote_not_enabled'"
Building this schema needs a read{{ err.detail.reference ? " of " + err.detail.reference + "" : "" }}{{ err.detail.expression ? " for the slot " + err.detail.expression + "" : "" }} that this run has not approved, and there is no terminal to ask on. Run it interactively to approve the read, or grant it in `permissions`.
::end-block

::block when="(err.detail.reason == 'network_denied' || err.detail.reason == 'slot_network_denied') && err.detail.remedy == 'setting'"
Building this schema needs a read{{ err.detail.reference ? " of " + err.detail.reference + "" : "" }}{{ err.detail.expression ? " for the slot " + err.detail.expression + "" : "" }}, and `permissions.network` is `deny`. Set `permissions.network` to `ask` or `allow`, or change the schema so it does not need the read.
::end-block

::block when="(err.detail.reason == 'network_denied' || err.detail.reason == 'slot_network_denied') && err.detail.remedy != 'setting'"
Building this schema needs a read{{ err.detail.reference ? " of " + err.detail.reference + "" : "" }}{{ err.detail.expression ? " for the slot " + err.detail.expression + "" : "" }}, and `permissions.network` is `deny`. Allow the host for this run (`--allow host=HOST`), or set `permissions.network` to `ask` or `allow`, or change the schema so it does not need the read.
::end-block

::block when="err.detail.reason == 'denied' || err.detail.reason == 'slot_denied' || err.detail.reason == 'remote_denied'"
Building this schema needs a read{{ err.detail.reference ? " of " + err.detail.reference + "" : "" }}{{ err.detail.expression ? " for the slot " + err.detail.expression + "" : "" }} that `permissions` refuse. Allow the read in `permissions`, or change the schema so it does not need it.
::end-block

::block when="err.detail.reason == 'approval_failed'"
Building this schema needs a read{{ err.detail.reference ? " of " + err.detail.reference + "" : "" }}, and asking for its approval failed. The cause is shown below.
::end-block

::block when="err.detail.reason == 'schema_slot_failed'"
A template slot in the document's `$schema` could not be resolved, so the document has no schema to be checked against. Approve or allow the read the slot needs, or correct the slot.
::end-block

::block when="err.detail.name"
The read was requested by `{{ err.detail.name }}`.
::end-block

::block when="err.detail.grants_needed"
Approving needs these grants:

::map err.detail.grants_needed
- {{ i.kind }} `{{ i.target }}`, {{ i.scope }}
::end-map
::end-block

::block when="err.detail.property"
The schema declaration is at `{{ err.detail.property }}`.
::end-block

::block when="err.detail.file"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}

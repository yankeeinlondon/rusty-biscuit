---
title: 'Schema Not Allowed{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(baseline_slots, remote_unsupported, bundle_boundary, trigger_forbidden_constraint, unsupported_merge_reference, union_reference, trigger_schema_referenced, slot_not_allowed_in_kind, slot_not_allowed_in_baseline, slot_refused, unread_detail, read_usage_entry, unproven_usage_entry; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the reference as written
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        field: string -> the place in the trigger, written from `match` down
        constraint: string -> the forbidden constraint keyword
        schema_path: string -> the JSON Pointer of the failing keyword in the lowered schema
        suggestion: string -> the spelling to use instead
        expression: string -> the slot expression as written
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: schema/not-allowed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: task.md
        line: 3
    detail:
        reason: remote_unsupported
        reference: https://example.com/task.yaml
        certain: true
---

::block when="err.detail.reason == 'baseline_slots' || err.detail.reason == 'slot_not_allowed_in_baseline'"
A baseline schema cannot hold template slots{{ err.detail.expression ? ": " + err.detail.expression + "" : "" }}. Write the baseline's definitions literally.
::end-block

::block when="err.detail.reason == 'remote_unsupported'"
The schema reference `{{ err.detail.reference }}` is a remote URL; a schema can only be read from a local file. Copy the schema into the repository and reference that file.
::end-block

::block when="err.detail.reason == 'bundle_boundary'"
The schema reference `{{ err.detail.reference }}` reaches outside the schema bundle it belongs to, so it was refused before anything was read. Reference a schema inside the bundle.
::end-block

::block when="err.detail.reason == 'trigger_forbidden_constraint'"
The match condition for `{{ err.detail.property }}` at `{{ err.detail.field }}` uses `{{ err.detail.constraint }}`, which a trigger match cannot use: it would read files, import types, or supply values. Keep match conditions to simple type and value checks.
::end-block

::block when="err.detail.reason == 'unsupported_merge_reference'"
A schema joined to another uses a reference at `{{ err.detail.schema_path }}` whose meaning would change once merged: a `$id`, an anchor, a dynamic or external reference, or a local reference outside `#/$defs/…`. Rewrite it as a `#/$defs/…` reference.
::end-block

::block when="err.detail.reason == 'union_reference'"
The union type `{{ err.detail.name }}` used at `{{ err.detail.property }}` cannot take the operation written after it. Apply value constraints to its arms, or use `[]` only over arms that are not already lists.
::end-block

::block when="err.detail.reason == 'trigger_schema_referenced'"
`$schema` references the schema-trigger file `{{ err.detail.reference }}`. Triggers activate by placement and match, never by reference; reference its payload `{{ err.detail.suggestion }}` instead.
::end-block

::block when="err.detail.reason == 'slot_not_allowed_in_kind'"
A document-kind definition cannot hold template slots{{ err.detail.expression ? ": " + err.detail.expression + "" : "" }}{{ err.detail.name ? " (kind: " + err.detail.name + ")" : "" }}. Write the definition literally.
::end-block

::block when="err.detail.reason == 'slot_refused'"
The slot `{{ err.detail.expression }}` was refused before it was evaluated: it reads something this schema may not read. Change the slot so it reads only what the document allows.
::end-block

::block when="err.detail.reason == 'unread_detail'"
The event template declares `{{ err.detail.property }}`{{ err.detail.name ? " (" + err.detail.name + ")" : "" }}, but neither its title nor its body reads it. Read the field, or name its consumer in `detail-usage`.
::end-block

::block when="err.detail.reason == 'read_usage_entry'"
The `detail-usage` entry `{{ err.detail.property }}` names a field the title or body already reads. Remove the entry.
::end-block

::block when="err.detail.reason == 'unproven_usage_entry'"
The `detail-usage` entry `{{ err.detail.property }}` names a field no producer of this template's codes supplies. Remove the entry, or read the field only where it exists.
::end-block

::block when="err.detail.file"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}

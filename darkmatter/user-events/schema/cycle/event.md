---
title: 'Circular Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(import_cycle, non_descending_cycle, reference_cycle, reference_depth_exceeded, recursive_default, trigger_payload_cycle, slot_cycle; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        reference: string -> the reference as written
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        expression: string -> the slot expression as written
        chain: string -> the files or references in visit order
        limit: number(integer) -> the depth limit that was reached
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: schema/cycle
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: reference_cycle
        chain: schemas/a.yaml -> schemas/b.yaml -> schemas/a.yaml
        certain: true
---

::block when="err.detail.reason == 'import_cycle'"
Named-type references nest deeper than the resolver expands: `{{ err.detail.chain }}`. Shorten the chain of references, or check for a reference that leads back to where it started.
::end-block

::block when="err.detail.reason == 'non_descending_cycle'"
The named type `{{ err.detail.name }}`, referenced at `{{ err.detail.property }}`, belongs to a cycle that never descends into a child value, so no document can satisfy it. A recursive type must reach itself only through an object property or an array element.
::end-block

::block when="err.detail.reason == 'reference_cycle'"
The `$schema` file references lead back to a file already being resolved: `{{ err.detail.chain }}`. Break the loop by making one file define its schema instead of referencing another.
::end-block

::block when="err.detail.reason == 'reference_depth_exceeded'"
The `$schema` file references form a chain deeper than the {{ err.detail.limit }}-file limit, though no file repeats: `{{ err.detail.chain }}`. Point the first reference closer to the file that defines the schema.
::end-block

::block when="err.detail.reason == 'recursive_default'"
Applying defaults would never end: `{{ err.detail.reference }}` repeats{{ err.detail.property ? " at " + err.detail.property + "" : " at the document root" }} without descending into the value. Remove the default, or the reference, that brings it back.
::end-block

::block when="err.detail.reason == 'trigger_payload_cycle'"
A schema-trigger payload resolves to another schema-trigger file, `{{ err.detail.file }}`{{ err.detail.chain ? " (through " + err.detail.chain + ")" : "" }}. A payload must name an ordinary schema file; triggers activate by placement and match, never by reference.
::end-block

::block when="err.detail.reason == 'slot_cycle'"
The slot `{{ err.detail.expression }}` needs its own result{{ err.detail.name ? " through the template type " + err.detail.name + "" : "" }}, so it can never be resolved. Change the slot so it does not read the schema it is building.
::end-block

::block when="err.detail.file && err.detail.reason != 'trigger_payload_cycle'"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}

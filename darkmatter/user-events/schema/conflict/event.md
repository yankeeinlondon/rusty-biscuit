---
title: 'Conflicting Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(slot_suffix_conflict, constraint_conflict, conflicting_defaults, host_trigger_conflict, trigger_case_fold_collision, trigger_mixed_mapping, kind_duplicate, inherited_contract_changed, duplicate_category; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        expression: string -> the slot expression as written
        schema_path: string -> the JSON Pointer of the failing keyword in the lowered schema
        field: string -> the place in the trigger, written from `match` down
        certain: boolean -> whether the failure is proven rather than inferred
        triggers: "{ file: string(required), name: string }[]"
example:
    code: schema/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: conflicting_defaults
        property: status
        schema_path: /properties/status
        certain: true
---

::block when="err.detail.reason == 'slot_suffix_conflict'"
The value of the slot `{{ err.detail.expression }}`{{ err.detail.property ? " at " + err.detail.property + "" : "" }} conflicts with what is written after the slot. Remove the authored suffix, or change the slot so its value does not already carry it.
::end-block

::block when="err.detail.reason == 'constraint_conflict'"
The constraints applied to the named type `{{ err.detail.name }}` at `{{ err.detail.property }}` contradict each other, so no value could satisfy them. Remove or align the constraints that disagree; each one taking part is shown below.
::end-block

::block when="err.detail.reason == 'conflicting_defaults'"
The property `{{ err.detail.property }}` declares different defaults at schema location `{{ err.detail.schema_path }}`, usually on different union arms. A default is never chosen by arm, so a property may declare only one; keep one default.
::end-block

::block when="err.detail.reason == 'host_trigger_conflict'"
Two schema triggers matched for the `{{ err.detail.name }}` host and cannot be layered{{ err.detail.property ? ": both decide " + err.detail.property : " at their root rules" }}. Change one trigger so they agree, or narrow their matches so only one applies.

::map err.detail.triggers
- `{{ i.file }}`{{ i.name ? " (" + i.name + ")" : "" }}
::end-map
::end-block

::block when="err.detail.reason == 'trigger_case_fold_collision'"
Two schema-trigger files in `{{ err.detail.file }}` have names that differ only by letter case, so they would activate differently on case-sensitive and case-insensitive file systems. Rename one of them.
::end-block

::block when="err.detail.reason == 'trigger_mixed_mapping'"
The match mapping at `{{ err.detail.field }}` mixes structural keys (`all`, `group`, `none`, `min-match`, `$path`) with property conditions. Put them in separate mappings and combine them with `all:`.
::end-block

::block when="err.detail.reason == 'kind_duplicate'"
More than one schema definition claims `kind: {{ err.detail.name }}`, so none of them can be selected. Remove or rename the duplicate definition; each one is listed below.
::end-block

::block when="err.detail.reason == 'inherited_contract_changed'"
This event template changes the detail field `{{ err.detail.property }}`{{ err.detail.name ? " (" + err.detail.name + ")" : "" }} that it inherits from its parent template. A child keeps each inherited field's type, constraints, and presence; declare the field exactly as the parent does.
::end-block

::block when="err.detail.reason == 'duplicate_category'"
The `categories:` entry `{{ err.detail.property }}` repeats the category `{{ err.detail.name }}`, which an earlier entry already declares; names are compared after trimming. Remove one of the two entries.
::end-block

::block when="err.detail.file && err.detail.reason != 'trigger_case_fold_collision'"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}

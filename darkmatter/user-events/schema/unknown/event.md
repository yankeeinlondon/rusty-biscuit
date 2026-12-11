---
title: 'Unknown Schema Type{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_named_type, unresolved_reference, unknown_usage_path, unknown_consumer, undeclared_category; required) -> the failure, as a token a lifecycle handler can match
        name: string -> the named type, kind, function, or trigger label involved
        property: string -> the authored path of the failing declaration
        category: string -> the category name a `category(...)` annotation gives
        namespace_file: string -> the namespace file whose `categories:` list was checked
        reference: string -> the reference as written
        schema_path: string -> the JSON Pointer of the failing keyword in the lowered schema
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: schema/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: unknown_named_type
        name: Priorty
        property: priority
        certain: true
---

::block when="err.detail.reason == 'unknown_named_type'"
`{{ err.detail.name }}`, used at `{{ err.detail.property }}`, is not a named type the schema defines or imports. Correct the name, define the type, or import it with `Name@file`.
::end-block

::block when="err.detail.reason == 'unresolved_reference'"
The `$ref` `{{ err.detail.reference }}` at `{{ err.detail.schema_path }}` names no definition in its schema. Point it at an existing `#/$defs/…` entry.
::end-block

::block when="err.detail.reason == 'unknown_usage_path'"
The `detail-usage` entry `{{ err.detail.property }}` names `{{ err.detail.name }}`, which is not a declared detail field. Declare the field, or remove the entry.
::end-block

::block when="err.detail.reason == 'unknown_consumer'"
The `detail-usage` entry `{{ err.detail.property }}` names the consumer `{{ err.detail.name }}`; use `lifecycle` or `report`.
::end-block

::block when="err.detail.reason == 'undeclared_category'"
The annotation `category({{ err.detail.category }})` at `{{ err.detail.property }}` names a category that the `categories:` list of `{{ err.detail.namespace_file }}` does not declare. Names match exactly, letter case included: add `{{ err.detail.category }}` to that list, or change the annotation to a name the list declares.
::end-block

::block when="err.detail.file"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}

---
title: 'Inline Contract Names a Local Type{{ err.detail.type_name ? ": " + err.detail.type_name : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(this_import; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        contract: string(required) -> the `as` contract as written
        type_name: string(required) -> the type the contract names from the writing document
        name: string -> the function whose call was checked before it ran
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: data/not-allowed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: this_import
        contract: Person[]
        type_name: Person
        name: load_data
        certain: true
---

The contract `{{ err.detail.contract }}` names the type `{{ err.detail.type_name }}` from this document, but an inline `as` contract has no document of its own to declare types in. Import the type from a file instead, such as `{{ err.detail.type_name }}@./types.yaml`.

::block when="err.detail.name"
The call was checked before `{{ err.detail.name }}()` ran.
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

::code {{ err.location }}

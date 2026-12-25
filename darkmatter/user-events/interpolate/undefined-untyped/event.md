---
title: '{{ err.detail.member ? "Undefined Member: " + err.detail.member + " of " + err.detail.name : "Undefined Variable: " + err.detail.name }}'
severity: warn
detail-usage:
    certain: lifecycle
    site: report
$schema:
    detail:
        $constraints: {closed: true}
        name: string(required) -> the variable as written, or the object whose member is read
        member: string -> the member its object's declared type does not have
        declared_type: string -> the object's declared type
        suggestion: string -> the property name the reference most likely means
        site: enum(interpolation, condition) -> the operation that reads the value
        consequence: enum(null) -> what the evaluated read produced; absent for an editor prediction
        certain: boolean -> whether the read was evaluated rather than predicted by the editor
example:
    code: interpolate/undefined-untyped
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 5
    detail:
        name: nmae
        suggestion: name
        site: interpolation
        certain: false
---

::block when="err.detail.member"
A substitution reads `{{ err.detail.member }}` of `{{ err.detail.name }}`, but `{{ err.detail.name }}` is declared as `{{ err.detail.declared_type }}`, which has no such member. Check the member's spelling against that type, or add the member to the type.
::end-block

::block when="!err.detail.member"
A substitution reads `{{ err.detail.name }}`, which has no value at run time and no type in the document's `$schema`.{{ err.detail.suggestion ? " Did you mean `" + err.detail.suggestion + "`?" : "" }}

Check the spelling. If the value is optional, declare it in the document's `$schema` so an empty value is expected.
::end-block

::block when="err.detail.consequence == 'null'"
The read produced `null`, so the substitution rendered as empty text.
::end-block

::code {{ err.location }}

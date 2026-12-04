---
title: '{{ detail.member ? "Undefined Condition Member: " + detail.member + " of " + detail.name : "Undefined Condition Variable: " + detail.name }}'
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        name: string(required)
        suggestion: string
        certain: boolean
        member: string
        declared_type: string
        site: enum(interpolation, condition)
        consequence: string
example:
    code: condition/undefined-untyped
    origin: author
    disposition: correctable
    at: '2026-11-30T09:36:00Z'
    detail:
        name: enablde
        suggestion: enabled
---

While checking a condition, Darkmatter found
{{ detail.member ? "a member that its object's known type does not declare" : "a variable with no value at run time and no type in the document's schema" }}.

Check the spelling{{ detail.suggestion ? " or try " + detail.suggestion : "" }}.
If an absent value is intended, declare the variable as optional in the
schema and handle the absent case in the condition.

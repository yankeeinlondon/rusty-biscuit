---
title: '{{ err.detail.member ? "Undefined Member: " + err.detail.member + " of " + err.detail.name : "Undefined Variable: " + err.detail.name }}'
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        hint: string
        notes: string[]
        name: string(required)
        suggestion: string
        certain: boolean
        member: string
        declared_type: string
        site: enum(interpolation, condition)
        consequence: string
        reference_details:
            $constraints: {closed: true}
            reason: string
            construct: string
            reference: string
            failure: string
            base: string
            resolved: string
            searched: string[]
            suggestions: string[]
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
---

While substituting values into the document, Darkmatter found
{{ err.detail.member ? "a member that its object's known type does not declare" : "a variable with no value at run time and no type in the document's schema" }}.

- Check the spelling{{ err.detail.suggestion ? " or try " + err.detail.suggestion : "" }}.
- If the variable is optional, declare it in the document's `$schema` so
  Darkmatter knows an empty value is allowed.

---
title: Required Prompt Property
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        property: string(required) -> the top-level required property the completion check judges
        problem: enum(missing, invalid; required) -> whether the property is absent or holds a value its declaration refuses
        certainty: enum(certain, possible; required) -> whether the available facts prove the problem or only allow it
example:
    code: output/required-property
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    location: {file: prompt.md}
    detail:
        property: revision
        problem: missing
        certainty: certain
---

The required property `{{ err.detail.property }}` {{ err.detail.certainty == "certain" ? "is" : "may be" }} {{ err.detail.problem == "missing" ? "missing" : "invalid" }} at completion. {{ err.detail.problem == "missing" ? "Supply it at launch, set it in a lifecycle action that runs before completion, or mark it eager so the caller is asked for it." : "Make sure every value written to it before completion has its declared type, or correct its declaration." }}

::code {{ err.location }}

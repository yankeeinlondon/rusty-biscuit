---
title: Ambiguous Host Integration
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(ambiguous_hosts; required) -> the check that found the document ambiguous
        hosts: string[] -> the registered hosts that each identify the document
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: integration/ambiguous
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: ambiguous_hosts
        hosts:
            - claude
            - codex
        certain: true
---

::block when="err.detail.reason == 'ambiguous_hosts'"
More than one registered host identifies this document:

::map err.detail.hosts
- `{{ i }}`
::end-map

No host's schema applies until exactly one does. Narrow the hosts' identification rules, or remove the registration that should not apply here.
::end-block

::code {{ err.location }}

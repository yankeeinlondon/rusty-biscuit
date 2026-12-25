---
title: Host Identification Matches Every Document
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(identify_too_broad; required) -> the check that refused the identification rule
        reference: string -> the `register` entry as written
        name: string -> the display label of the refused member
        property: string -> the bundle member holding the rule
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: integration/always-true
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: identify_too_broad
        reference: ./hosts/claude/host.yaml
        property: triggers/claude.trigger.yaml
        certain: true
---

::block when="err.detail.reason == 'identify_too_broad'"
The host registration{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} identifies its documents with a rule{{ err.detail.property ? " in `" + err.detail.property + "`" : "" }}{{ err.detail.name ? " (`" + err.detail.name + "`)" : "" }} that every document satisfies, so it cannot tell this host's documents apart from any other. Narrow the rule to the document properties that establish this host.
::end-block

::code {{ err.location }}

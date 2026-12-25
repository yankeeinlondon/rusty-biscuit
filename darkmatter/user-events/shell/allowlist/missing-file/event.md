---
title: 'Shell Policy File Is Missing{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        reference: string -> the policy file reference as written
example:
    code: shell/allowlist/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reference: ./shell-policy.yaml
---

The shell policy file{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} does not exist, so no command it would approve can run. Create the file, or correct the reference.

::code {{ err.location }}

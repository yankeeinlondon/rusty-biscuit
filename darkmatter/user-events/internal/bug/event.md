---
title: Internal Error
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        reason: string(required)
example:
    code: internal/bug
    origin: internal
    disposition: unrecoverable
    at: '2026-11-30T09:37:00Z'
    detail:
        reason: an expected producer classification was unavailable
---

The tool encountered an unexpected internal failure: {{ detail.reason }}.

Keep the command and input that produced this failure and report them to
the tool's maintainers. Retrying with the same input may produce the same
failure.

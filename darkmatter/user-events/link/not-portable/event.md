---
title: Link Has No Portable Destination
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        reason: string(required)
        reference: string(required)
        failure: string
        consequence: string
        certain: boolean
example:
    code: link/not-portable
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: No portable reference reaches this destination, so the absolute path was preserved.
        reference: /external/guide.md
        failure: no-portable-anchor
        consequence: preserved
---

{{ err.detail.reason }}

To make the link portable, choose a destination under a repository, home, or portable environment anchor. If the original destination is intentional, keep the link as it is.

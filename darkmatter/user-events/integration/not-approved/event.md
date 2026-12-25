---
title: Host Integration Is Not Approved
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(registration_not_approved; required) -> the approval the registration lacks
        reference: string -> the `register` entry as written
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: integration/not-approved
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: registration_not_approved
        reference: ./hosts/claude/host.yaml
        certain: true
---

::block when="err.detail.reason == 'registration_not_approved'"
The host registration{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} needs approval that this run does not have{{ err.detail.certain ? "" : ", as far as can be determined" }}. Review what the host's integration requests, and approve it through the permission settings of {{ err.app == "claudine" ? "Claudine" : err.app == "dmls" ? "the language server" : "`md`" }}.
::end-block

::code {{ err.location }}

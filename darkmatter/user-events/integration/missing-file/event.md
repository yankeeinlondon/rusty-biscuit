---
title: '{{ err.detail.reason == "member_missing" ? "Host Bundle Member Is Missing" : "Host Manifest Is Missing" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(manifest_missing, member_missing; required) -> which file of the registration is missing
        reference: string -> the `register` entry as written
        name: string -> the display label of the missing member
        property: string -> the bundle member that is missing
        value: string -> the member path the manifest lists
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: integration/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: manifest_missing
        reference: ./hosts/claude/host.yaml
        certain: true
---

::block when="err.detail.reason == 'manifest_missing'"
The host registration{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} names no existing manifest. Correct the `register` entry, or remove it.
::end-block

::block when="err.detail.reason == 'member_missing'"
The host registration{{ err.detail.reference ? " `" + err.detail.reference + "`" : "" }} lists the member `{{ err.detail.value }}`{{ err.detail.property && err.detail.property != err.detail.value ? " (at `" + err.detail.property + "`)" : "" }}{{ err.detail.name ? " (`" + err.detail.name + "`)" : "" }}, but the bundle does not contain it. Restore the file, or regenerate the manifest.
::end-block

::code {{ err.location }}

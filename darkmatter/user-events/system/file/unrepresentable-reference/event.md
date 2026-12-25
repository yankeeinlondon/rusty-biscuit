---
title: 'File Reference Cannot Be Stored: {{ err.detail.reference }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        destination: string -> the file the action would have written
        property: string -> where the value sits in the written data, as a JSON Pointer such as `/spec` or `/files/0`
        reference: string -> the file reference as authored, which selected the file the value names
example:
    code: system/file/unrepresentable-reference
    origin: environment
    disposition: correctable
    at: '2026-12-14T09:34:00Z'
    detail:
        destination: docs/other.md
        property: /spec
        reference: '%deep.md'
---

The file selected by `{{ err.detail.reference }}` cannot be written to `{{ err.detail.destination }}` at `{{ err.detail.property }}`: no reference read from that file would select it, so nothing was written. A name on its path is not valid text or would be read as reference syntax, such as a folder named like an environment variable placeholder. Rename that folder or file, then run again.

::code {{ err.location }}

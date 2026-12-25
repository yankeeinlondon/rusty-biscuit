---
title: 'Sequence Target Is Missing{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    base: lifecycle
    resolved: lifecycle
    searched: report
    suggestions: report
    failure: report
    resolution.kind: report
    resolution.effective_kind: report
    resolution.base_dir: report
    resolution.repository_root: report
    resolution.resolved: report
    resolution.candidates[].path: report
    resolution.candidates[].provenance: report
    resolution.candidates[].disposition: report
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(missing_document, reference_not_found, invalid_file_reference, declaration_load; required) -> what was not found, as a token a lifecycle handler can match
        property: string -> the authored path, or the field, that names the file
        executable: string -> the executable key whose reference names the file
        reference: string -> the reference as written
        event: string -> the lifecycle event holding the reference
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote, invalid_syntax, missing_context, no_match, unsupported_remote, permission_io) -> the resolver's class of failure
        resolved: string -> the file the reference was looked for at
        base: string -> the directory a relative reference resolves from
        searched: string[] -> every location the reference was looked for in, in order, when there was more than one
        suggestions: string[] -> files nearby with a similar name
        resolution: >-
            { kind: enum(explicit_relative, implicit_relative, absolute, magic, repository_root, repository_scoped, home, vault, url), effective_kind: enum(explicit_relative, implicit_relative, absolute, magic, repository_root, repository_scoped, home, vault, url), base_dir: string, repository_root: string,
            candidates: { path: string(required), provenance: enum(repository, source, package_root, package_area, home, magic, vault, absolute, local_root; required), disposition: enum(missing, non_file, matched, io, search_root; required) }[], resolved: string }
            -> the resolver's probe: where it looked, in order
        literal_glob: boolean -> the reference holds a glob character, which a file reference reads literally
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: sequence/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: seq.yaml
        line: 3
    detail:
        reason: reference_not_found
        property: sequence[0].prompt
        executable: prompt
        reference: ./steps/draft.md
        resolved: /work/steps/draft.md
        certain: true
---

::block when="err.detail.reason == 'missing_document'"
The `{{ err.detail.property }}` reference `{{ err.detail.reference }}` names no document. Create the document before a real run, or correct the reference.
::end-block

::block when="err.detail.reason == 'reference_not_found'"
The `{{ err.detail.executable }}:` reference `{{ err.detail.reference }}` names no file. Create the file, or correct the reference.
::end-block

::block when="err.detail.reason == 'invalid_file_reference'"
`{{ err.detail.property }}` names `{{ err.detail.reference }}`, and no file exists there. Create the file, or correct the path.
::end-block

::block when="err.detail.reason == 'declaration_load'"
The schema that the sequence declaration `{{ err.detail.property }}` names references a file that does not exist. Create the file, or correct the reference.
::end-block

::block when="err.detail.event"
The reference is in the `{{ err.detail.event }}` event.
::end-block

::block when="err.detail.literal_glob"
A file reference reads `*`, `?`, and `[` literally. Name one file; to match a set of files, use a form that accepts a glob reference.
::end-block

::code {{ err.location }}

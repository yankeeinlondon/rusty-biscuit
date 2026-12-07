---
title: '{{ err.detail.reason == "blank_reference" || err.detail.reason == "not_a_file_reference" || err.detail.reason == "remote_reference" || err.detail.reason == "recursive_reference" || err.detail.reason == "reference_outside_repository" ? "Malformed Permissions Reference" : err.detail.reason == "invalid_property_path" ? "Malformed Configuration Path" : "Permissions Reference Cannot Be Followed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(blank_reference, not_a_file_reference, remote_reference, recursive_reference, reference_outside_repository, target_unresolvable, target_missing, target_outside_repository, target_not_a_file, target_links_refused, target_committed_unreadable, target_chained_reference, target_without_block, target_invalid_block, target_needs_repository, invalid_property_path, schema_violation; required) -> the check that refused the reference
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration declares the reference
        property: string -> the JSON pointer of the setting holding the reference
        value: string -> the reference as written, for a refusal of its spelling
        reference: string -> the reference as written, for a refusal of its target
        target: string -> the file the reference resolved to
        next: string -> the further reference the target's `permissions` holds
        git_error: string -> Git's own message about the commit it could not read, quoted
        link_failure: enum(cycle, too_many, not_utf8) -> why the committed symbolic links to the target cannot be followed
        link: string -> the committed path of the symbolic link the walk stopped at
        validator_message: string -> the schema validator's own message, quoted
        real_run: enum(refuses_permission, refuses_file) -> what a real run does about this refusal, reported by a dry run
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: config/malformed-path
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: remote_reference
        revision: repository_worktree
        property: /permissions
        value: https://example.com/policy.yaml
        certain: true
---

::block when="err.detail.reason == 'blank_reference'"
The `permissions` setting is an empty reference. Write the path of the file that holds the `permissions` mapping, or write the mapping inline.
::end-block

::block when="err.detail.reason == 'not_a_file_reference'"
`{{ err.detail.value }}` is not a file reference. Write a relative path, or one starting with `~/`, `&`, or `^`.
::end-block

::block when="err.detail.reason == 'remote_reference'"
`{{ err.detail.value }}` is a URL, but the `permissions` block must be a local file. Copy the block into a local file and reference that file.
::end-block

::block when="err.detail.reason == 'recursive_reference'"
`{{ err.detail.value }}` is a search across several files, but a `permissions` reference must name exactly one file.
::end-block

::block when="err.detail.reason == 'reference_outside_repository'"
`{{ err.detail.value }}` names a file outside the repository. A repository configuration may only reference a file inside the repository, written relative to it.
::end-block

::block when="err.detail.reason == 'schema_violation'"
The `permissions` reference does not match the configuration schema. The validator reported: `{{ err.detail.validator_message }}`. Write the path of one local file.
::end-block

::block when="err.detail.reason == 'invalid_property_path'"
A configuration value{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} is not addressed by a valid property path. Correct the setting's name.
::end-block

::block when="err.detail.reason == 'target_unresolvable' || err.detail.reason == 'target_missing' || err.detail.reason == 'target_outside_repository' || err.detail.reason == 'target_not_a_file' || err.detail.reason == 'target_links_refused' || err.detail.reason == 'target_committed_unreadable' || err.detail.reason == 'target_chained_reference' || err.detail.reason == 'target_without_block' || err.detail.reason == 'target_invalid_block' || err.detail.reason == 'target_needs_repository'"
The `permissions` reference `{{ err.detail.reference }}`{{ err.detail.target ? " names `" + err.detail.target + "`, which" : "" }} {{ err.detail.reason == "target_unresolvable" ? "cannot be resolved to a file" : err.detail.reason == "target_missing" ? "does not exist" : err.detail.reason == "target_outside_repository" ? "lies outside the repository" : err.detail.reason == "target_not_a_file" ? "is not a file" : err.detail.reason == "target_links_refused" ? (err.detail.link_failure == "cycle" ? "is reached through committed symbolic links that lead back to one already followed" + (err.detail.link ? ", at `" + err.detail.link + "`" : "") : err.detail.link_failure == "not_utf8" ? "is reached through the committed symbolic link" + (err.detail.link ? " `" + err.detail.link + "`" : "") + ", whose target is not UTF-8 text" : "is reached through more committed symbolic links than Darkmatter follows") : err.detail.reason == "target_committed_unreadable" ? "cannot be read from the commit at `HEAD`" + (err.detail.git_error ? " (Git reported: `" + err.detail.git_error + "`)" : "") : err.detail.reason == "target_chained_reference" ? "holds another reference (`" + err.detail.next + "`) instead of a `permissions` mapping; references do not chain" : err.detail.reason == "target_without_block" ? "has no `permissions` mapping" : err.detail.reason == "target_invalid_block" ? "holds an invalid `permissions` block" : "needs a repository to resolve in" }}. Fix that file, or point `permissions` at another file{{ err.detail.revision == "user" && err.app == "md" ? ", or run `md init --inline` to write the block back inline" : "" }}{{ err.detail.revision == "user" ? "" : ", or write the block inline in the repository configuration" }}.
::end-block

::block when="err.detail.revision == 'repository_head'"
This reference is declared in the commit at `HEAD`, so commit the correction too: a change only in the working copy leaves it broken.
::end-block

::block when="err.detail.real_run"
This is a dry run: {{ err.detail.real_run == "refuses_permission" ? "a real run refuses every read and command that needs the permission" : "a real run refuses this configuration before it starts" }}.
::end-block

::code {{ err.location }}

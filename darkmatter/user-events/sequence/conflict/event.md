---
title: Conflicting Sequence Executables
severity: error
detail-usage:
    property: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(exclusive_executable, write_back_collision, reference_cycle, prep_cycle, proxy_cycle, group_catalog_duplicate; required) -> the conflict, as a token a lifecycle handler can match
        property: string -> the authored path of the conflicting construct
        step: number(integer) -> the one-based position of the step
        executables: string[] -> the executable keys the step declares
        group: string -> the parallel group, or the group the catalog defines twice
        target: string -> the file both tasks write back to, or the document a hand-off would re-enter
        tasks: string[] -> the two tasks that write back to the same file
        chain: string[] -> the documents on the cycle, in order
        limit: number(integer) -> the most hops a chain of hand-offs may take
        catalog: string -> the group catalog that defines the group twice
        certain: boolean -> whether the conflict is proven rather than inferred
example:
    code: sequence/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: seq.yaml
        line: 2
    detail:
        reason: exclusive_executable
        property: sequence[0]
        step: 1
        executables: [shell, prompt]
        certain: true
---

::block when="err.detail.reason == 'exclusive_executable'"
{{ is_number(err.detail.step) ? "Step " : "This task" }}{{ err.detail.step }} declares more than one executable: {{ as_csv(err.detail.executables) }}. A task runs exactly one executable, or the document's body when it declares none. Keep one, and move each of the others into a task of its own.
::end-block

::block when="err.detail.reason == 'write_back_collision'"
Two tasks in the parallel group `{{ err.detail.group }}` would write back to `{{ err.detail.target }}`: {{ as_csv(err.detail.tasks) }}. Parallel write-backs to one file would race. Give the parallel legs distinct inline-compose targets. To write to the same file, put the writers in one nested `sequence:`.
::end-block

::block when="err.detail.reason == 'reference_cycle'"
The sequence's references form a cycle: they return to a file they already left, so preparing it would never finish. The references, in order:

::map err.detail.chain
- `{{ i }}`
::end-map

Remove one of these references.
::end-block

::block when="err.detail.reason == 'prep_cycle' || err.detail.reason == 'proxy_cycle'"
The `{{ err.detail.reason == "prep_cycle" ? "prep" : "proxy" }}` to `{{ err.detail.target }}` would re-enter a document that is still running, or take more than {{ err.detail.limit }} hops. The active chain, in order:

::map err.detail.chain
- `{{ i }}`
::end-map

Stop the chain before it returns to a document on it, for example with a `when:` condition on the action.
::end-block

::block when="err.detail.reason == 'group_catalog_duplicate'"
The catalog `{{ err.detail.catalog }}` defines the group `{{ err.detail.group }}` more than once, so the reference does not say which to run. Define the group once in the catalog.
::end-block

::code {{ err.location }}

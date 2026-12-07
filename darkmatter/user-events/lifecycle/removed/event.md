---
title: '{{ err.detail.name ? "Removed Lifecycle Syntax: " + err.detail.name : err.detail.property ? "Removed Lifecycle Syntax: " + err.detail.property : "Removed Lifecycle Syntax" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(removed_grammar, set_positional_removed, short_form_removed, renamed_event; required) -> which removed form was written, as a token a lifecycle handler can match
        property: string -> the authored path of the removed spelling
        name: string -> the removed spelling, or the event name as written
        rule: enum(stack, action_verb, action_guarded, action_list, say_first, route, payload, renamed, loop_fail_fast, referenced_container_event, sequence_key) -> which removed spelling was written
        action: string -> the verb the removed spelling named or sat under
        replacement: string -> the name that replaces it, either the host's name for a renamed event or the value to read in place of a retired one
        owner: enum(root, task, group) -> for a removed sequence key, the object it is written on
        value: string -> the removed key's value, where it selects the advice
        authored: string -> the removed call as written
        suggestion: string -> the same action rewritten in the supported form
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: lifecycle/removed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: renamed_event
        property: composed
        name: composed
        replacement: start
        certain: true
---

::block when="err.detail.reason == 'removed_grammar' && err.detail.rule != 'renamed' && err.detail.rule != 'sequence_key' && err.detail.rule != 'referenced_container_event'"
`{{ err.detail.name }}` has been removed from the lifecycle grammar, and a document that uses it does not run.
::end-block

::block when="err.detail.rule == 'renamed'"
`{{ err.detail.name }}` is a retired name, and a document that reads it does not run.
::end-block

::block when="err.detail.rule == 'sequence_key'"
`{{ err.detail.name }}` is no longer a key of a {{ err.detail.owner == "root" ? "sequence" : err.detail.owner }}, and a sequence that uses it does not run.
::end-block

::block when="err.detail.rule == 'referenced_container_event'"
`{{ err.detail.name }}` is a container event, and it is written on a task that only refers to its container. A sequence that does this does not run.
::end-block

::block when="err.detail.rule == 'renamed'"
Read `{{ err.detail.replacement }}` instead.
::end-block

::block when="err.detail.rule == 'loop_fail_fast'"
A loop has no `fail_fast`: a pass that fails ends the loop unless a `failure` event handles it, either the looping document's own or the looping container's. Remove the key, and add a `failure` event to keep going after a failed pass. `fail_fast` is a key of a `group:` object.
::end-block

::block when="err.detail.rule == 'referenced_container_event'"
Put the event on an inline `sequence:` list or inside a `group:` object, or write it in the sequence document this task refers to.
::end-block

::block when="err.detail.rule == 'sequence_key' && err.detail.name == 'setup'"
Run the preparation as its own task ahead of this one: a `side_effect:` task for an action, or a `shell:` task for a command.
::end-block

::block when="err.detail.rule == 'sequence_key' && err.detail.name == 'teardown'"
Put the cleanup in a group's `finalize:` event. A single task can be wrapped in a group of one.
::end-block

::block when="err.detail.rule == 'sequence_key' && err.detail.name == 'execution'"
Remove `execution`: the legs of a group always run together. For work that must run in order, use a nested `sequence:`.
::end-block

::block when="err.detail.rule == 'sequence_key' && err.detail.name == 'execution' && err.detail.value == 'serial'"
For example, write `sequence: [{name: first, shell: command}]`, as a group leg where needed.
::end-block

::block when="err.detail.rule == 'sequence_key' && err.detail.name == 'fail_fast'"
`fail_fast` is a key of a `group:` object only. Move it onto the group whose legs it should stop, or remove it.
::end-block

::block when="err.detail.rule == 'stack'"
Write the event as an ordered list of actions, for example `start: [ { info: "…" } ]`.
::end-block

::block when="err.detail.rule == 'action_verb'"
Write the verb as the key, as `- {{ err.detail.action }}: …`, and its named parameters as a mapping under that key.
::end-block

::block when="err.detail.rule == 'action_guarded'"
Put the guarded actions under `then:`, or write them beside `when` as sibling verbs.
::end-block

::block when="err.detail.rule == 'action_list'"
List the actions directly, one verb per item, for example `- shell: "…"`.
::end-block

::block when="err.detail.rule == 'say_first'"
Use `say`, and put it where it should run: the items of a list run in the order written.
::end-block

::block when="err.detail.rule == 'route'"
Remove `route`. It was never read; messaging routes come from the host's configuration.
::end-block

::block when="err.detail.rule == 'payload'"
Name the payload `text`, as `{{ err.detail.action }}: { text: … }`.
::end-block

::block when="err.detail.reason == 'set_positional_removed'"
The positional `set: [key, value]` form has been removed. Write `set: {property: value}` instead.
::end-block

::block when="err.detail.reason == 'short_form_removed'"
The call form `{{ err.detail.authored }}` for an action has been removed. Write the action as `verb: value`, or in its long form with named parameters.
::end-block

::block when="err.detail.reason == 'short_form_removed' && err.detail.suggestion"
For example: `{{ err.detail.suggestion }}`
::end-block

::block when="err.detail.reason == 'renamed_event'"
This host names the `{{ err.detail.name }}` event `{{ err.detail.replacement }}`. Write `{{ err.detail.replacement }}:` instead.
::end-block

::block when="err.detail.property && err.detail.property != err.detail.name && err.detail.reason != 'renamed_event'"
It is written at `{{ err.detail.property }}`.
::end-block

::code {{ err.location }}

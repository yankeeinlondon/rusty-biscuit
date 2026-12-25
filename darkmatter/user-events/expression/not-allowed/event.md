---
title: 'Expression Not Allowed Here{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(context_not_captured, function_context_not_captured, execution_nonce_unavailable, unavailable_global, reserved_name, invalid_root, duplicate_global, unknown_global, omitted_declared_global, contradicts_declaration, invalid_reason_code, deferred_key_read, nested_span_in_literal, slot_forbidden_binding, slot_forbidden_function, effectful_call, host_call, coordinate_read, unsafe_substitution, err_not_available, with_whole_mapping, with_dynamic_key, shell_template_refused, shell_late_binding, shell_target_identity, provider_circular, icmp_not_granted, rejected_prefix, relative_tree_escape, outside_repository, unresolvable, invalid_context; required) -> why the expression cannot run here, as a token a lifecycle handler can match
        name: string -> the variable, global, function, or key the refusal concerns
        reference: string -> the address a refused probe names, or the glob reference a function was given
        base_dir: string -> the directory a relative glob is resolved from
        permission: enum(icmp) -> the permission the refused probe needed
        consequence: enum(null) -> what the refused call evaluated to instead
        property: string -> the authored path that holds the expression
        expression: string -> the expression or nested span as authored
        literal: string -> the quoted string that holds a nested span, quotes included
        suggestion: string -> an equivalent expression that is allowed here
        group: string -> the context capture group the read needs
        scope: string -> the evaluation scope of the global
        value: string -> the host's unavailability reason code, the reason code a registration declared, or the repository sigil a glob reference starts with
        expected_type: string -> what the global's declaration says
        actual_type: string -> what the runtime entry supplied
        os_error: string -> the operating system's own words, quoted
        event: string -> the lifecycle event the expression runs in
        command: string -> the shell command as authored
        task: string -> the sequence task that holds the expression
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
example:
    code: expression/not-allowed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 4
    detail:
        reason: context_not_captured
        name: ctx.branch
        group: git
        certain: true
---

::block when="err.detail.reason == 'context_not_captured' || err.detail.reason == 'function_context_not_captured'"
`{{ err.detail.name }}` reads the `{{ err.detail.group }}` context group, which this composition request did not capture. This is a problem with the program that started the composition, not the document: it must capture the document's context requirements before composing.
::end-block

::block when="err.detail.reason == 'execution_nonce_unavailable'"
`{{ err.detail.name }}` needs a random value for this run, and the operating system could not supply one: `{{ err.detail.os_error }}`. Run the document again once the system's random source is available.
::end-block

::block when="err.detail.reason == 'unavailable_global'"
`{{ err.detail.name }}` is not available in the `{{ err.detail.scope }}` scope{{ err.detail.value ? " (`" + err.detail.value + "`)" : "" }}. Read it only where the host provides it, or guard the read with a condition.
::end-block

::block when="err.detail.reason == 'reserved_name' || err.detail.reason == 'invalid_root' || err.detail.reason == 'duplicate_global' || err.detail.reason == 'unknown_global' || err.detail.reason == 'omitted_declared_global' || err.detail.reason == 'contradicts_declaration' || err.detail.reason == 'invalid_reason_code'"
The host's registration of the global `{{ err.detail.name }}` is invalid: {{ err.detail.reason == 'reserved_name' ? "it uses a reserved namespace name" : err.detail.reason == 'invalid_root' ? "a global must be a single identifier" : err.detail.reason == 'duplicate_global' ? "it is registered more than once" : err.detail.reason == 'unknown_global' ? "it is not declared for the scope `" + err.detail.scope + "`" : err.detail.reason == 'omitted_declared_global' ? "it is declared but has no runtime entry for the scope `" + err.detail.scope + "`" : err.detail.reason == 'contradicts_declaration' ? "its runtime entry for the scope `" + err.detail.scope + "` supplies " + err.detail.actual_type + " where the declaration says " + err.detail.expected_type : "its unavailability reason `" + err.detail.value + "` is not namespaced as `owner.reason`" }}. This is a defect in the host program, not the document.
::end-block

::block when="err.detail.reason == 'deferred_key_read'"
`{{ err.detail.property }}` reads `{{ err.detail.name }}` while that value is still being computed, so it cannot be read yet. Move the read so it does not depend on a value computed in the same pass.
::end-block

::block when="err.detail.reason == 'nested_span_in_literal'"
`{{ err.detail.expression }}` sits inside {{ err.detail.literal ? "the quoted string `" + err.detail.literal + "`" : "a quoted string" }}, where it is literal text and is never interpolated. Concatenate with `+` instead{{ err.detail.suggestion ? ", for example `" + err.detail.suggestion + "`" : "" }}.
::end-block

::block when="err.detail.reason == 'slot_forbidden_binding' || err.detail.reason == 'slot_forbidden_function'"
The schema slot expression{{ err.detail.expression ? " `" + err.detail.expression + "`" : "" }} {{ err.detail.reason == 'slot_forbidden_binding' ? "reads a value" : "calls a function" }} that a schema slot may not use. A slot is evaluated before the document runs, so it can read only values and functions that are known at that point.
::end-block

::block when="err.detail.reason == 'effectful_call' || err.detail.reason == 'host_call'"
The template calls `{{ err.detail.name }}`, which is {{ err.detail.reason == 'host_call' ? "a host function" : "a function with an effect" }}. A message template may call only pure built-in functions.
::end-block

::block when="err.detail.reason == 'coordinate_read'"
The template reads `{{ err.detail.name }}`, a line or column coordinate. A template places source text with an excerpt instead; keep coordinates for lifecycle handlers.
::end-block

::block when="err.detail.reason == 'unsafe_substitution'"
The template substitutes a value where it could change the Markdown structure of the message. Put the expression in ordinary text or inline code.
::end-block

::block when="err.detail.reason == 'err_not_available'"
`{{ err.detail.property }}` reads `err`, but the `{{ err.detail.event }}` event has no error to read. Read `err` only in a `failure` handler.
::end-block

::block when="err.detail.reason == 'with_whole_mapping' || err.detail.reason == 'with_dynamic_key'"
`{{ err.detail.property }}` {{ err.detail.reason == 'with_dynamic_key' ? "has the computed key `" + err.detail.name + "`" : "computes the whole `with:` mapping from one expression" }}. A `with:` mapping must spell each key as a static string; compute only the values.
::end-block

::block when="err.detail.reason == 'shell_template_refused'"
The shell command `{{ err.detail.command }}` at `{{ err.detail.property }}` substitutes a value that cannot be placed into a command safely. Pass the value through a declared, scalar property.
::end-block

::block when="err.detail.reason == 'shell_late_binding' || err.detail.reason == 'shell_target_identity'"
The shell command `{{ err.detail.command }}` in {{ err.detail.task }} reads `{{ err.detail.name }}`, {{ err.detail.reason == 'shell_target_identity' ? "which names the task's own target, so it cannot be known before the command runs" : "which is not known until after the command must be prepared" }}. Read a value that is already known when the task starts.
::end-block

::block when="err.detail.reason == 'provider_circular'"
The setting `{{ err.detail.property }}` of {{ err.detail.task }} reads `{{ err.detail.name }}`, the very identity that setting selects. Write the setting from a value that does not depend on the choice.
::end-block

::block when="err.detail.reason == 'icmp_not_granted'"
`{{ err.detail.name }}()` did not probe `{{ err.detail.reference }}`, because no `--allow host=…` entry grants the `{{ err.detail.permission }}` permission for that address, so the call evaluated to `{{ err.detail.consequence }}`. Grant the address or a range that contains it with `--allow host=`, or remove the call.
::end-block

::block when="err.detail.reason == 'rejected_prefix'"
`{{ err.detail.name }}` was given the glob reference `{{ err.detail.reference }}`, which starts with a form a glob cannot search: a remote URL has no local directory to list, and the `%` recursive modifier is redundant because a glob already searches recursively. Write a local pattern without that prefix.
::end-block

::block when="err.detail.reason == 'relative_tree_escape'"
`{{ err.detail.name }}` was given the glob reference `{{ err.detail.reference }}`, which climbs out of the file tree it is resolved in{{ err.detail.base_dir ? ", " + err.detail.base_dir : "" }}. A relative glob stays below its starting directory: point it at files inside that tree, or start it from the repository root with `&`.
::end-block

::block when="err.detail.reason == 'outside_repository'"
`{{ err.detail.name }}` was given the glob reference `{{ err.detail.reference }}`, which starts with `{{ err.detail.value }}` and so searches from a repository, but no repository contains this document. Write the pattern relative to the document, or compose it inside a repository.
::end-block

::block when="err.detail.reason == 'unresolvable'"
`{{ err.detail.name }}` was given the glob reference `{{ err.detail.reference }}`, which cannot be resolved to a directory to search. Check the part of the pattern before its first wildcard.
::end-block

::block when="err.detail.reason == 'invalid_context'"
`{{ err.detail.name }}` cannot resolve a glob reference here, because this document has no file location to search from. Compose the document from a file, or use an absolute pattern.
::end-block

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.via == 'condition'"
The expression is the condition of a `when=` option.
::end-block

::block when="err.detail.list"
The expression is in the template of the list key `{{ err.detail.list.key }}`{{ err.detail.list.id ? ", in the row `" + err.detail.list.id + "`" : "" }}.

::block when="err.detail.list.row"
The failing row is number {{ err.detail.list.row }}.
::end-block
::end-block

::code {{ err.location }}

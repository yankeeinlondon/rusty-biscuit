---
title: 'Ambiguous Parameter{{ err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(number_under_missing_parent, agent_hint_ambiguous, multiple_installed, file_choice_pending; required) -> what was wrong, as a token a lifecycle handler can match
        property: string -> the property whose value is ambiguous
        value: any -> the value as written or passed
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config) -> where the value came from
        reference: string -> the reference that matches more than one file
        suggestions: string[] -> the candidates it could mean, in order
        file: string -> the document a setter path could not be applied to
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: parameters/ambiguous
    origin: author
    app: claudine
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: agent_hint_ambiguous
        property: agent
        value: cl
        suggestions: [claude, claudish]
        certain: true
---

::block when="err.detail.reason == 'number_under_missing_parent'"
The setter path `{{ err.detail.property ? err.detail.property : "/" }}` uses a number under a parent that does not exist yet, so it could mean a list position or a key. Create the parent first, or quote the segment as a key.
::end-block

::block when="err.detail.reason == 'agent_hint_ambiguous'"
The agent `{{ err.detail.value }}` matches more than one provider. Name one of them exactly.
::end-block

::block when="err.detail.reason == 'multiple_installed'"
`{{ err.detail.property ? err.detail.property : "/" }}` lists more than one installed provider, and this run cannot ask which to use. Name one provider, or run interactively to choose.
::end-block

::block when="err.detail.reason == 'file_choice_pending'"
`{{ err.detail.reference }}` names no file, so an interactive run asks which file to use{{ err.detail.property && err.detail.property != err.detail.reference ? " for " + err.detail.property : "" }}. Pass the file's path to run without the choice.
::end-block

::block when="err.detail.suggestions"
The candidates are:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.via == 'setter' && err.detail.file"
The setter was applied to `{{ err.detail.file }}`.
::end-block

::block when="err.detail.via"
The value comes from {{ err.detail.via == "caller" ? "the caller" : err.detail.via == "setter" ? "a setter" : err.detail.via == "with" ? "a task's with: values" : err.detail.via == "parent" ? "the parent document" : err.detail.via == "state" ? "a value set while the document ran" : err.detail.via == "default" ? "a default the caller supplied" : err.detail.via == "schema-default" ? "the schema default" : err.detail.via == "frontmatter" ? "the document's frontmatter" : err.detail.via == "file" ? "a style file" : err.detail.via == "composition" ? "composition" : err.detail.via == "environment" ? "the environment" : err.detail.via == "config" ? "the configuration" : err.detail.via }}.
::end-block

::code {{ err.location }}

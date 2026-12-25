---
title: '{{ err.detail.property == "model" ? "Model Selection Is Missing" : "Agent Selection Is Missing" }}'
severity: error
detail-usage:
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    mode: lifecycle
    frontmatter_agent_present: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(model_missing, composition_model_required, model_required, model_selection_failed, no_runnable_providers, selection_unavailable, interactive_selection_required, no_agent, conditional_set, unverifiable_target, multiple_installed, no_provider; required) -> what is missing, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        property: string -> the setting that selects the missing agent or model
        env_vars: string[] -> the provider's environment variables that can name a model
        provider_origin:
            - "{ file: string(required), key: string(required), line: number(integer; min(1); required), column: number(integer; min(1); required) }"
            - "{ supplier: string(required) }"
        mode: enum(tty, non_tty) -> whether the run could ask on a terminal
        installed: string[] -> the installed providers the run could have used
        favorite_agent: string -> the configured preferred agent
        frontmatter_agent_present: boolean -> whether the document names an agent
        task: string -> the sequence task that has no agent
        document: string -> the prompt document an agent can be named in
        step_agent: enum(movable, unusable) -> whether the provider a step's own agent key names is installed, when the step writes one where its prompt does not read it
        suggestion: string -> the installed provider the step's own agent key names
        inputs_file: string -> the file whose task supplies the prompt's inputs, when that is not the step itself
        real_run: enum(asks_to_choose, fails_non_interactive, fails_before_tasks) -> what a real run does about this finding, reported by a dry run
        consulted: "{ source: string(required), state: enum(not_given, not_set, chosen, at_launch, unusable; required), value: string, why: enum(no_provider, unknown_provider, not_installed, multiple_installed, none_installed), binary: string, see: string }[] -> each place a dry run read for the provider, in order, the value it wrote, why an unusable value selects no provider (with the `binary` a provider that is not installed runs as), and, as `see`, the task key the message explains above, when the task wrote its value there and not in this place"
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/missing
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: model_required
        provider: OpenCode
        property: model
        env_vars: [OPENCODE_MODEL]
---

::block when="err.detail.reason == 'model_missing' || err.detail.reason == 'model_required' || err.detail.reason == 'composition_model_required'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} needs a model in a non-interactive run, and none was given. Pass `-m <model>`, add `model:` to the prompt's frontmatter, or configure a default model in the provider's own settings.
::end-block

::block when="err.detail.env_vars"
These environment variables can also name the model:
::end-block

::map err.detail.env_vars
- `{{ i }}`
::end-map

::block when="err.detail.provider_origin.supplier"
The provider was supplied by {{ err.detail.provider_origin.supplier }}.
::end-block

::block when="err.detail.reason == 'model_selection_failed'"
No model could be selected for {{ err.detail.provider ? err.detail.provider : "the provider" }}. Pass `-m <model>`, or add `model:` to the prompt's frontmatter.
::end-block

::block when="err.detail.reason == 'no_runnable_providers'"
No provider can run this document: every provider is either not installed or excluded. Install a provider, or remove the exclusion.
::end-block

::block when="err.detail.reason == 'selection_unavailable'"
No provider was selected, and this run could not ask for one. Pass a provider flag such as `--claude`, or set `agent` in the document.
::end-block

::block when="err.detail.reason == 'selection_unavailable' && err.detail.favorite_agent"
The configured preferred agent is `{{ err.detail.favorite_agent }}`.
::end-block

::block when="err.detail.reason == 'interactive_selection_required'"
No provider was selected, and there is no terminal to ask on. Pass a provider flag such as `--claude`, or set `agent` in the document.
::end-block

::block when="err.detail.reason == 'no_agent' && !err.detail.task"
The document names no agent, and none was given on the command line. Set `agent` in the document, or pass a provider flag such as `--claude`.
::end-block

::block when="err.detail.reason == 'no_agent' && err.detail.task"
{{ err.detail.task }} has no agent: nothing supplies `{{ err.detail.property }}`. Set `agent` in the task's document or its `with`, or pass a provider flag.
::end-block

::block when="err.detail.reason == 'conditional_set'"
This task relies on a `set` that runs later to supply `{{ err.detail.property }}`, so its agent is unknown until then. Supply an agent in the caller or in the task's target document.
::end-block

::block when="err.detail.reason == 'unverifiable_target'"
The task's target is resolved only when it runs, and nothing upstream supplies `{{ err.detail.property }}`. Supply an agent in the caller or in the task's target document.
::end-block

::block when="err.detail.reason == 'multiple_installed'"
More than one of the listed providers is installed, so none was chosen. Narrow the list to one installed provider.
::end-block

::block when="err.detail.reason == 'no_provider'"
Nothing selects a provider here.
::end-block

::block when="err.detail.reason == 'no_provider' && !err.detail.step_agent && err.detail.document"
Add `agent: <provider>` to `{{ err.detail.document }}`, or run with `--provider <provider>`.
::end-block

::block when="err.detail.reason == 'no_provider' && !err.detail.step_agent && !err.detail.document"
Add `agent: <provider>` to the document, or run with `--provider <provider>`.
::end-block

::block when="err.detail.step_agent"
The step's own `agent:` is not read by the prompt it runs.
::end-block

::block when="err.detail.step_agent == 'movable' && err.detail.inputs_file"
Move `agent:` and its value into `with:` beside `prompt:` in `{{ err.detail.inputs_file }}`, or run with `--provider {{ err.detail.suggestion }}`.
::end-block

::block when="err.detail.step_agent == 'movable' && !err.detail.inputs_file"
Move `agent:` and its value into the task's `with:`, or run with `--provider {{ err.detail.suggestion }}`.
::end-block

::block when="err.detail.step_agent == 'unusable' && err.detail.inputs_file"
Set `agent:` to an installed provider in `with:` beside `prompt:` in `{{ err.detail.inputs_file }}`, or run with `--provider <provider>`.
::end-block

::block when="err.detail.step_agent == 'unusable' && !err.detail.inputs_file"
Set `agent:` to an installed provider in the task's `with:`, or run with `--provider <provider>`.
::end-block

::block when="err.detail.installed"
Installed providers:
::end-block

::map err.detail.installed
- `{{ i }}`
::end-map

::block when="err.detail.consulted"
The places read for a provider, in order:
::end-block

::map err.detail.consulted
- {{ i.source }}: {{ i.state == 'not_given' ? "not given" : i.state == 'not_set' ? "not set" : i.state == 'chosen' ? "chosen" : i.state == 'at_launch' ? "decided when the task runs" : i.why == 'no_provider' ? "names no provider" : i.why == 'unknown_provider' ? "not a known provider" : i.why == 'not_installed' ? "not installed, since `" + i.binary + "` is not on PATH" : i.why == 'multiple_installed' ? "more than one listed provider is installed, so a run asks" : i.why == 'none_installed' ? "no listed provider is installed" : "not usable" }}{{ i.value ? " (" + i.value + ")" : "" }}{{ i.see ? ", see `" + i.see + ":` above" : "" }}
::end-map

::block when="err.detail.real_run == 'asks_to_choose'"
An interactive run asks you to choose a provider here.
::end-block

::block when="err.detail.real_run == 'fails_non_interactive'"
A non-interactive run fails here.
::end-block

::block when="err.detail.real_run == 'fails_before_tasks'"
The run fails before any task starts.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block

---
description: |-
    Implements a plan phase by phase.

    - if an appropriately named _specification_ or _design_ file is found in the same directory then they will be referenced to in the log's frontmatter as well as the prose content 
$schema:
    phase: number(required;default(1)) -> the phase of the plan to start with
    total-phases: number(required) -> the total number of phases the plan has
    plan: file(eager; required; match(**/*plan*.md)) -> the _plan file_ which is being implemented
    spec: file(eager; match(**/*spec*.md)) -> the _specification file_ which the plan was based on
    commit-message: string -> if you pass in a git commit message then it will be used as the git message instead of using AI to calcuate it
    log: file -> the implementation's log file
    stop-before-phase: number -> read from the plan; the first phase that must not start (a hold placed on the plan)
yolo: true
agent: claude
model: opus
commit-message: ""
plan: "{{ spec ? dirname(absolute(spec)) + '/plan.md'  : null }}"
phase: "{{ file_exists(plan) ? frontmatter(plan, 'phase') || frontmatter(plan, 'start-phase') || 1 : null }}"
area: "{{ ctx.area ? '**area:** ' + ctx.area + ', ' : '' }}"
total-phases: |-
    {{
        file_exists(plan)
            ? frontmatter(plan, 'total-phases') || frontmatter(plan, 'phases') || 0
            : 0
    }}
spec: |-
    {{
        file_exists(plan)
            ? file_exists(dirname(absolute(plan)) + '/spec.md')
                ? dirname(absolute(plan)) + '/spec.md'
                :  null
            : null
    }}
stop-before-phase: "{{ file_exists(plan) ? frontmatter(plan, 'stop-before-phase') : null }}"
# The implementation's log file
log: "{{ dirname(absolute(spec || plan)) + '/implementation-log.md' }}"
# A `depends-on` entry is a `{date}-{name}` directory, active or `_completed`, in
# `features/` or `fixes/` of the spec's own area or of the repository root. A
# spec in another area is named by its path from the repository root. The
# expression language has no list iteration, so the first three are checked
# explicitly; a longer list only warns.
spec-area: "{{ spec ? dirname(dirname(dirname(absolute(spec)))) : null }}"
dependency-list: "{{ spec ? frontmatter(spec, 'depends-on') || [] : [] }}"
dependencies: "{{ is_string(dependency-list) ? [dependency-list] : dependency-list }}"
dependency-name-0: "{{ length(dependencies) > 0 ? (contains(dependencies[0], '/') ? parent_dir(dependencies[0]) : dependencies[0]) : null }}"
dependency-name-1: "{{ length(dependencies) > 1 ? (contains(dependencies[1], '/') ? parent_dir(dependencies[1]) : dependencies[1]) : null }}"
dependency-name-2: "{{ length(dependencies) > 2 ? (contains(dependencies[2], '/') ? parent_dir(dependencies[2]) : dependencies[2]) : null }}"
dependency-0: "{{ dependency-name-0 ? (contains(dependencies[0], '/') && file_exists(dependencies[0]) ? dependencies[0] : first(find_files(spec-area + '/features/{' + dependency-name-0 + ',_completed/' + dependency-name-0 + '}/spec.md')) || first(find_files(spec-area + '/fixes/{' + dependency-name-0 + ',_completed/' + dependency-name-0 + '}/spec.md')) || first(find_files(ctx.repo_root + '/features/{' + dependency-name-0 + ',_completed/' + dependency-name-0 + '}/spec.md')) || first(find_files(ctx.repo_root + '/fixes/{' + dependency-name-0 + ',_completed/' + dependency-name-0 + '}/spec.md'))) : null }}"
dependency-1: "{{ dependency-name-1 ? (contains(dependencies[1], '/') && file_exists(dependencies[1]) ? dependencies[1] : first(find_files(spec-area + '/features/{' + dependency-name-1 + ',_completed/' + dependency-name-1 + '}/spec.md')) || first(find_files(spec-area + '/fixes/{' + dependency-name-1 + ',_completed/' + dependency-name-1 + '}/spec.md')) || first(find_files(ctx.repo_root + '/features/{' + dependency-name-1 + ',_completed/' + dependency-name-1 + '}/spec.md')) || first(find_files(ctx.repo_root + '/fixes/{' + dependency-name-1 + ',_completed/' + dependency-name-1 + '}/spec.md'))) : null }}"
dependency-2: "{{ dependency-name-2 ? (contains(dependencies[2], '/') && file_exists(dependencies[2]) ? dependencies[2] : first(find_files(spec-area + '/features/{' + dependency-name-2 + ',_completed/' + dependency-name-2 + '}/spec.md')) || first(find_files(spec-area + '/fixes/{' + dependency-name-2 + ',_completed/' + dependency-name-2 + '}/spec.md')) || first(find_files(ctx.repo_root + '/features/{' + dependency-name-2 + ',_completed/' + dependency-name-2 + '}/spec.md')) || first(find_files(ctx.repo_root + '/fixes/{' + dependency-name-2 + ',_completed/' + dependency-name-2 + '}/spec.md'))) : null }}"
missing-dependencies: "{{ (dependency-name-0 && !dependency-0 ? '- `' + dependencies[0] + '`\n' : '') + (dependency-name-1 && !dependency-1 ? '- `' + dependencies[1] + '`\n' : '') + (dependency-name-2 && !dependency-2 ? '- `' + dependencies[2] + '`\n' : '') }}"
unimplemented-dependencies: "{{ (dependency-0 && frontmatter(dependency-0, 'implemented') != true ? '- `' + dependencies[0] + '`\n' : '') + (dependency-1 && frontmatter(dependency-1, 'implemented') != true ? '- `' + dependencies[1] + '`\n' : '') + (dependency-2 && frontmatter(dependency-2, 'implemented') != true ? '- `' + dependencies[2] + '`\n' : '') }}"
initialize:
    - when: "missing-dependencies"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` depends on specs that were not found, so whether they are implemented is unknown:

                {{missing-dependencies}}
          - error: "the spec {{spec}} lists `depends-on` entries that were not found; correct the name, or give a spec in another area by its path from the repository root"
    # A spec built on unimplemented work would stop at its own prerequisite
    # gate only after a full Phase 1; refuse before launching an agent.
    - when: "unimplemented-dependencies"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` depends on work that is not implemented yet:

                {{unimplemented-dependencies}}
          - error: "the spec {{spec}} lists `depends-on` entries that are not `implemented: true`; implement them first"
    - when: "length(dependencies) > 3"
      then:
          - warn: "`{{parent_dir(spec)}}` lists {{length(dependencies)}} dependencies; only the first three were checked for `implemented: true`"
    # Fail before Phase 1 rather than discover the open rulings an hour into it.
    - when: "spec && frontmatter(spec, 'needs-rulings') == true"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` still needs rulings before it can be implemented:

                {{ as_ordered_list(frontmatter(spec, 'required-rulings') || []) }}
          - error: "the spec {{spec}} sets `needs-rulings: true`; record the rulings (or set `needs-rulings: false`) before running the implementation"
    - ensure_file: "{{log}}"
    - when: "!total-phases || total-phases <= 0"
      then:
          - warn: "The plan `{{plan}}` does not provide metedata on how many _phases_ the plan has!"
          - message: "The plan `{{plan}}` does not provide metedata on how many _phases_ the plan has!"
          - error: "for a plan to be implemented using the **implement-plan** prompt, you need to ensure the plan ({{plan}}) has set either `total-phases` or `phases` Frontmatter property!"
    - when: "!is_empty(frontmatter(plan, 'open-questions'))"
      then:
          - warn: |-
                the plan `{{parent_dir(plan)}}` has **{{ length(frontmatter(plan, 'open-questions')) }}** open question(s); resolve them in the spec, then remove `open-questions` from {{link(plan)}}:

                {{ as_ordered_list(frontmatter(plan, 'open-questions')) }}
          - error: "the plan `{{parent_dir(plan)}}` has unresolved `open-questions`; implementation will not start until they are resolved"
    - when: "total-phases && phase > total-phases"
      then:
          - message: "every phase of `{{parent_dir(plan)}}` is already implemented (`phase` is {{phase}} of {{total-phases}})"
          - error: "nothing to implement: the plan ({{plan}}) records `phase: {{phase}}`, past its last phase ({{total-phases}})"

start:
    # Checked in `start` so every loop pass, not only the first, honors the
    # hold before an agent launches.
    - when: "stop-before-phase && phase >= stop-before-phase"
      then:
          - message: "⛔  `{{parent_dir(plan)}}` is on hold before phase **#{{stop-before-phase}}**; see the hold in {{link(plan)}}"
          - error: "the plan {{plan}} sets `stop-before-phase: {{stop-before-phase}}`; phase {{phase}} must not start until the hold is lifted"
    - message: "🎬  implementing phase **#{{phase}}** of `{{parent_dir(plan)}}` (**repo**: {{ctx.repo}},{{area}} **agent:** {{ctx.agent}}/{{ctx.model}}, **branch:** {{ctx.branch}}, **host:** {{ctx.hostname}})"
    # `start` (not `initialize`) because a loop re-enters each phase here; the
    # body renders the same message for the agent itself.
    - when: "file_exists(log) && frontmatter(log, 'message-to-agent')"
      then:
          - message: |-
                The previous phase's agent has passed a message to this agent:

                {{file_exists(log) ? frontmatter(log, 'message-to-agent') : null}}
success: 
    - success: "Completed the implementation of <b>phase <yellow>{{phase}}</yellow></b> of the {{link(plan)}} plan (_on **{{ctx.hostname}}** host)"
    - message: "{{ loop.is_last ? '✅' : '🧑‍💻' }}  phase **{{phase}}** (_of {{total-phases}}_) of the plan `{{parent_dir(plan)}}` successfully completed ({{area}}, {{ctx.agent}}/{{ctx.model}})"
    - say: "Phase {{phase}} of the plan in the {{area}} {{ctx.area_description}}, was implemented successfully"
    # The agent writes the completion flags; this only surfaces a final
    # phase that exited without them, since marking them here could claim
    # gates the agent never finished.
    - when: "phase >= total-phases && (!frontmatter(plan, 'implemented') || (spec && !frontmatter(spec, 'implemented')))"
      then:
        - warn: "the final phase of `{{parent_dir(plan)}}` finished without setting `implemented: true` on the plan and spec; check the log before treating it as complete"
        - message: "⚠️  final phase of `{{parent_dir(plan)}}` finished without `implemented: true` on the plan and spec; check the log before treating it as complete"
    # Persisted before the commit so a rerun resumes after this phase; the
    # loop's counter lives only in memory. Not a `shell` action: those resolve
    # at pre-flight from the plan on disk, not this iteration's `phase`.
    - set_frontmatter: ["{{plan}}", "phase", "{{phase + 1}}"]
    - when: "ctx.dirty_files && !commit-message"
      then:
        - message: |-
            staging dirty files [{{ length(ctx.dirty_files) }}] from phase **#{{phase}}** in preparation for the git commit:

            {{ as_unordered_list(ctx.dirty_files) }}
        - shell: "git add {{ctx.repo_root}}"
        - shell: just commit
    - when: "ctx.dirty_files && commit-message"
      then:
        - message: |-
            staging all files from phase **#{{phase}}** in preparation for the git commit:

            {{ as_unordered_list(ctx.dirty_files) }}
        - shell: git add ..
        - shell: git commit -m "{{commit-message}}"
    - when: "!ctx.dirty_files"
      then:
          - message: phase {{phase}} of the plan made no file changes!
          - warn: phase {{phase}} of the plan made no file changes!
    # Reaching a hold is a successful stop: end the loop after this phase's
    # commit instead of entering the held phase and failing in `start`.
    - when: "stop-before-phase && phase + 1 >= stop-before-phase"
      then:
          - message: "⏸️  `{{parent_dir(plan)}}` stopped at its hold before phase **#{{stop-before-phase}}**; {{link(plan)}} says how to resume"
          - break: "plan hold"
blocked:
    message: "💥  phase **{{phase}}** (_of {{total-phases}}_) was **blocked** because it has shell commands which were not approved for execution!"
failure:
    # An overloaded or unreachable provider usually recovers within minutes,
    # and a fresh session picks the work up from the files on disk. A timeout
    # is excluded: repeating a run that ran out of time would not help. Once
    # the retries are spent this item ends the event, so the actions after it
    # do not run for that last failure.
    - when: "err.disposition == 'transient' && err.type != 'session'"
      then:
          - message: "⏳ phase **{{phase}}** of the plan `{{parent_dir(plan)}}` stopped on a temporary provider error; a fresh attempt starts while any of its 3 retries remain"
          - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
    - say: "Phase {{phase}} of a plan in {{ctx.area || ctx.repo }}, ran into problems!"
      message: "❌️  phase **{{phase}}** (_of {{total-phases}}_) failed in the plan `{{parent_dir(plan)}}` [repo: {{ctx.repo}}, agent: {{ctx.agent}}/{{ctx.model}}, host: {{ctx.hostname}}]: {{err.message}}."
      effect: sad-trombone
loop:
    until: "phase >= total-phases"
    action: "increment(phase)"
---
::block when="total-phases"
# Implement Phase {{phase}} of {{total-phases}}
::end-block
::block when="!total-phases"
# Implement Phase {{phase}}

> ⚠️ there was no `total-phases` set on this plan! This metadata missing may indicate a problem
::end-block

::file "../_no_formatting.md"

::file "../_frontmatter_edits.md"

Your task is to implement phase {{phase}} of the plan found in '@{{area}}/{{plan}}'.

- check off tasks in the plan -- marked by GFM todos (aka., `[ ]`) -- once they are complete
    - don't wait until the end of the phase
    - marking tasks complete in real time allows graceful recovery of the implementation of the plan if anything were to go wrong with the initial implementation of the plan

::block when="spec"
> **NOTE:** this plan is based on the specification file: {{spec}}
::end-block

::file "../_headless-orchestration.md"

## Logging

You will log your implementation progress to: {{log}}

::block when="!file_exists(log) || (markdown_body_empty(log) && is_empty(frontmatter(log)))"
- the log file for this implementation has not been started yet
- make sure the log file ({{log}}) exists -- it may already exist as an empty file -- and then write to it
- add the following sections:
    - `# Implementation Log for {{parent_dir(spec)}} ({{total-phases}} phases)` for the logs title
    - `## Phase {{phase}}` for the log entries of this phase
- then add the following metadata:
    - set `spec` to "{{spec}}"
    - set `plan` to "{{plan}}"
    - set `implemented-by` to "{{ctx.agent}}/{{ctx.model}}"
    - set `started-phase` to "{{phase}}"
::end-block

::block when="file_exists(log) && (!markdown_body_empty(log) || !is_empty(frontmatter(log)))"
- the log file already has content from earlier work; keep it and append to it
- you'll need to add a new H2 section `## Phase {{phase}}` to the document for log entries during this phase of the implementation
::block when="phase > 1"
- do not read the entries of earlier phases: the plan is your guide, and anything an earlier phase needed you to know is in its message below. The log is a record you append to; the one part you may read is a `## Phase {{phase}}` section an earlier, unfinished attempt at this phase left
::end-block
::end-block

::block when="file_exists(log) && frontmatter(log, 'message-to-agent')"
### Message from the Previous Phase's Agent

The agent that implemented the previous phase left this message for you:

{{file_exists(log) ? frontmatter(log, 'message-to-agent') : null}}
::end-block

## Test Design Requirements

Before changing implementation code, map every behavior changed by this phase
to a concrete test. For regressions, first add or identify a test that fails
for the reported behavior and succeeds only after the fix.

For every changed behavior:

- test the public observable result, not implementation details
- include the original failing input exactly
- include relevant representation variants, such as native versus quoted
YAML values, missing versus present values, and boundary values
- assert dependent outputs and downstream state, not only the immediate value
- include negative/error behavior where malformed or invalid input is possible
- name the boundary the behavior depends on and choose the fidelity rung (F1/F2/F3) and tier
required by `rust-testing`; unit coverage alone
is insufficient when behavior crosses crate, CLI, filesystem, terminal, or
persistence boundaries
- log important details of your work to {{log}} under the `## Phase {{phase}}` section

When changing parsers, schemas, templates, prompts, or configuration-driven
behavior:

- add at least one end-to-end test using the real shipped artifact and normal
invocation path
- include a repeated read/write/read round trip when values are persisted

::file "../_input-robustness.md"

A broad test suite passing does not substitute for a targeted regression test.
Before declaring the phase complete, report the requirement-to-test mapping,
the exact targeted tests added, the broader gates run, and every skipped or
pre-existing failure.

::file "../_test-tiers.md"

## Completion

You are done when:

- all functionality defined in phase {{phase}} has been implemented
- all tests are passing (using `just test` in the {{ctx.current_package_area}} package area), and every slow test has had its two attempts and is reported (see "Slow Tests: Two Attempts, Then Report")
- all tests meet the design requirements for testing (stated above)
- all lints are passing (using `just lint` in the {{ctx.current_package_area}} package area)
- all GFM tasks/todos in the plan have been completed (and have been marked as complete)
    - NOTE: you should mark tasks as complete as soon as you believe they are complete (e.g., implemented and any relevant tests suggest this is complete). Doing this allows an immediate feedback loop but also helps in recovering from a phase that didn't complete

### When the Test and Lint Gates May Be Skipped

`just test` and `just lint` are required unless the CI scope calculator shows
that this phase changed nothing any package reads. You do not decide that by
judgment; you decide it by running this from the repository root after all of
the phase's edits (including plan, log, and spec frontmatter) are saved:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs scripts/ci/ci-planner.sh calc select --
```

The uncommitted working tree is exactly this phase's changes, because each
earlier phase is committed when it succeeds.

- if the output has `"packages": []`, the gates may be skipped
    - record the command and its `packages` / `change_class` values in the log
      under `## Phase {{phase}}`, and state in your final summary that the
      gates were skipped and why
- in every other case run both gates, including when:
    - `packages` is non-empty: a "documentation" file such as a Markdown
      fixture, golden file, or `include_str!` target counts as source when
      compiled code reads it, and the calculator knows that while you may not
    - the command errors or its output cannot be read
    - you listed any file in `source_files_during_phase_{{phase}}`
- never skip a gate because the change is small, "only a rename", "only
  comments", or "only tests"; those all compile

### Plan and Log Frontmatter

- You must set the following Frontmatter properties to both the plan file ({{plan}}) and the implementation log ({{log}}):
    - `source_files_during_phase_{{phase}}` should be set to all source code files which were created or updated during this phase of the implementation; put an empty list (e.g., `[]`) if none
    - `docs_updated_during_phase_{{phase}}` should be set to all documentation files which were updated during this phase of the implementation; put an empty list (e.g., `[]`) if none
    - `docs_created_during_phase_{{phase}}` should be set to all documentation files which were created during this phase of the implementation; put an empty list (e.g., `[]`) if none
    - `skills_files_updated_during_phase_{{phase}}` should be set to all agent skill files which were updated during this phase of the implementation; put an empty list (e.g., `[]`) if none
    ::block when="ctx.is_monorepo"
    - set `packages` as a list of packages in the monorepo which were touched by the implementation in phase {{phase}}
        ::block when="phase > 1"
        - this is _not_ the first phase so be sure to _add_ the packages which were touched in this phase
        - the end goal when the plan is _fully_ implemented is to have this property represent the packages touched throughout all phases of the implementation
        ::end-block
    ::end-block

### Decisions Are Yours; the Human Reviews After Implementation

There is **no human in the loop between phases**. Every phase runs straight
into the next, and a human first looks at this work in the review that follows
the final phase. Never stop, pause, or wait for a sign-off, approval, or
ruling, even if the plan calls a step a "human gate" or a "sign-off": produce
the artifact, keep going, and let the review pick it up.

- when you meet a choice the plan does not settle, or find the plan or spec is
  wrong, choose the best option yourself, implement it, and keep going
- record each such choice by appending an item to the `decisions-for-review`
  list on the implementation log ({{log}}); keep the items earlier phases
  added. The first review reads this list. Each item is a YAML `|-` block,
  written without repo jargon, that states:
    - what you decided and what the plan or spec said
    - the alternatives and their trade-offs
    - what would need redoing if the reviewer picks another option
- do not add an item for something a repository rule already decides
  (verification scope, which test recipe ran, leaving cross-OS evidence to CI,
  not reformatting unrelated code, omitting tests of unchanged packages) or
  for the phase in which work landed; describe those in the log's narrative.
  Every item is something a reviewer must judge, so list only choices a
  reasonable author might reverse
- if later work depends on a decision a human might reverse, build it on your
  decision anyway; redoing it after review costs less than a stalled run
- the only reason to stop is that the phase **cannot be completed at all**
  (for example, a required credential or host is unavailable). Then fail the
  phase: say exactly what is blocked in your final output and in the log, and
  exit with an error, so the pipeline does not treat the run as finished

### Handoff to the Next Phase

Set this property on the implementation log ({{log}}), never on the spec or plan:

- if something happened during the implementation that you think is important to know for the agent who will implement the next phase then set the `message-to-agent` property with that message and it will be passed to the agent; be sure you've provided enough context that what you're communicating is clear.
    - `message-to-agent` holds only your message: replace any message left by an earlier phase, and remove the property if you have nothing to pass on

::block when="spec"
### Spec Frontmatter

The following Frontmatter properties must be set on the spec file ({{spec}}):

::block when="!frontmatter(spec, '$schema')"
::file ../_set_spec_schema.md 
::end-block
::end-block

::block when="phase == total-phases"
### Final Phase: Mark the Implementation Complete

This is the **last** phase of the plan. Once its work and gates are finished,
and before your final summary, set these Frontmatter properties:

- on the plan ({{plan}}) **and** the implementation log ({{log}}):
    - `source-code`: every source code file created or updated across all phases of the plan
    - `documentation`: every documentation file created or updated across all phases of the plan
    - `completed-phase`: `{{phase}}`
    - `implemented`: `true`
::block when="spec"
- on the spec ({{spec}}):
    - `implemented`: `true`
    - `implemented-by`: "{{ctx.agent}}/{{ctx.model}}"
::end-block

The pipeline reads these flags to decide what runs next, so the plan is not
complete until they are saved to disk.
::end-block

**IMPORTANT:** 

::block when="ctx.area && has_skill(ctx.area)"
- use the '{{area}}' skill during the implementation
::block when="phase == total-phases"
- do NOT move the spec directory into the `_completed` folder when the final phase is complete (that is done as a separate step which you are not responsible for)
::end-block
::end-block
- Do NOT commit or stage files to git, this will be done as a separate process.
- Report a summary of what you did including all the source files you changed.
- You do not need to run tests across the entire monorepo as this will take far too long. Only run the gates for the '{{ctx.current_package_area}}' package area plus the dependent-package tests described in "Test Scope", and skip the gates only as described in "When the Test and Lint Gates May Be Skipped".
- once the implementation is complete update the '{{ctx.current_package_area}}' if there were any notable changes needed in this skill
- you are running as part of a non-interactive session! Do not ask the user for feedback or permissions as they can not answer!

::file "../_finish-before-exit.md"

::file "../_test-scope.md"

::file "../_slow-tests-fail.md"

::file "../_os.md"

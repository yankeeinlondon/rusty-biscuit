---
description: |-
    Implements a plan phase by phase.

    - if an appropriately named _specification_ or _design_ file is found in the same directory then they will be referenced to in the log's frontmatter as well as the prose content
$schema:
    phase: number(required;default(1)) -> the phase of the plan to start with
    total_phases: number(required) -> the total number of phases the plan has
    plan: file(eager; required; match(**/*plan*.md)) -> the _plan file_ which is being implemented
    spec: file(eager; match(**/*spec*.md)) -> the _specification file_ which the plan was based on
    pass_icon: string
    commit_phase: boolean -> explicitly authorize a signed commit for each verified phase
    commit_message: string -> optional message for the signed commit
    log: file -> the implementation's log file
yolo: true
commit_phase: false
commit_message: ""
phase_recomposed: false
plan: "{{ spec ? dirname(absolute(spec)) + '/plan.md'  : null }}"
phase: "{{ file_exists(plan) ? frontmatter(plan, 'phase') || frontmatter(plan, 'start_phase') || 1 : null }}"
area: "{{ ctx.area ? ctx.area : ctx.is_monorepo ? 'monorepo-root' : 'repo-root' }}"
pass_icon: "{{ loop.is_last ? '✅' : '🧑‍💻' }}"
total_phases: |-
    {{
        file_exists(plan)
            ? frontmatter(plan, 'total_phases') || frontmatter(plan, 'phases') || 0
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
# Helper paths are absolute because lifecycle commands run beside this prompt.
phase_spec_path: "{{ spec ? absolute(spec) : null }}"
# The implementation's log file
log: "{{ dirname(absolute(spec || plan)) + '/implementation-log.md' }}"
env-allow: "{{ frontmatter(plan, 'env-allow') || [] }}"
# `depends_on` entries are `{date}-{name}` directories beside the spec or under
# its `_completed/` folder. The expression language has no list iteration, so
# the first three are checked explicitly; a longer list only warns.
dependency_dir: "{{ spec ? dirname(dirname(spec)) : null }}"
dependencies: "{{ spec ? frontmatter(spec, 'depends_on') || [] : [] }}"
dependency_0: "{{ length(dependencies) > 0 ? (file_exists(dependency_dir + '/' + dependencies[0] + '/spec.md') ? dependency_dir + '/' + dependencies[0] + '/spec.md' : file_exists(dependency_dir + '/_completed/' + dependencies[0] + '/spec.md') ? dependency_dir + '/_completed/' + dependencies[0] + '/spec.md' : null) : null }}"
dependency_1: "{{ length(dependencies) > 1 ? (file_exists(dependency_dir + '/' + dependencies[1] + '/spec.md') ? dependency_dir + '/' + dependencies[1] + '/spec.md' : file_exists(dependency_dir + '/_completed/' + dependencies[1] + '/spec.md') ? dependency_dir + '/_completed/' + dependencies[1] + '/spec.md' : null) : null }}"
dependency_2: "{{ length(dependencies) > 2 ? (file_exists(dependency_dir + '/' + dependencies[2] + '/spec.md') ? dependency_dir + '/' + dependencies[2] + '/spec.md' : file_exists(dependency_dir + '/_completed/' + dependencies[2] + '/spec.md') ? dependency_dir + '/_completed/' + dependencies[2] + '/spec.md' : null) : null }}"
unimplemented_dependencies: "{{ (dependency_0 && frontmatter(dependency_0, 'implemented') != true ? '- `' + dependencies[0] + '`\n' : '') + (dependency_1 && frontmatter(dependency_1, 'implemented') != true ? '- `' + dependencies[1] + '`\n' : '') + (dependency_2 && frontmatter(dependency_2, 'implemented') != true ? '- `' + dependencies[2] + '`\n' : '') }}"
initialize:
    # A spec built on unimplemented work would stop at its own prerequisite
    # gate only after a full Phase 1; refuse before launching an agent.
    - when: "unimplemented_dependencies"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` depends on work that is not implemented yet:

                {{unimplemented_dependencies}}
          - error: "the spec {{spec}} lists `depends_on` entries that are not `implemented: true`; implement them first"
    - when: "length(dependencies) > 3"
      then:
          - warn: "`{{parent_dir(spec)}}` lists {{length(dependencies)}} dependencies; only the first three were checked for `implemented: true`"
    # Fail before Phase 1 rather than discover the open rulings an hour into it.
    - when: "spec && frontmatter(spec, 'needs_rulings') == true"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` still needs rulings before it can be implemented:

                {{ as_ordered_list(frontmatter(spec, 'required_rulings') || []) }}
          - error: "the spec {{spec}} sets `needs_rulings: true`; record the rulings (or set `needs_rulings: false`) before running the implementation"
    - when: "!total_phases || total_phases <= 0"
      then:
          - warn: "The plan `{{plan}}` does not provide metadata on how many _phases_ the plan has!"
          - message: "The plan `{{plan}}` does not provide metadata on how many _phases_ the plan has!"
          - error: "for a plan to be implemented using the **implement-plan** prompt, you need to ensure the plan ({{plan}}) has set either `total_phases` or `phases` Frontmatter property!"
    - when: "!is_empty(frontmatter(plan, 'open_questions'))"
      then:
          - warn: |-
                the plan `{{parent_dir(plan)}}` has **{{ length(frontmatter(plan, 'open_questions')) }}** open question(s); resolve them in the spec, then remove `open_questions` from {{link(plan)}}:

                {{ as_ordered_list(frontmatter(plan, 'open_questions')) }}
          - error: "the plan `{{parent_dir(plan)}}` has unresolved `open_questions`; implementation will not start until they are resolved"
start:
    # A guarded runtime argument keeps both calls in typed argv mode.
    - set:
        phase_expected: "{{ '' + phase }}"
        phase_mode: "{{ commit_phase == true ? 'commit' : 'worktree' }}"
    - when: "phase_expected && phase_mode"
      then:
        - when: "phase_spec_path"
          then:
            - set: { phase_begin: "$(claudine implementation-phase begin --plan {{ absolute(plan) }} --log {{ absolute(log) }} --spec {{ phase_spec_path }} --expected-phase {{ phase_expected }} --mode {{ phase_mode }})::result::no-cache" }
          else:
            - set: { phase_begin: "$(claudine implementation-phase begin --plan {{ absolute(plan) }} --log {{ absolute(log) }} --expected-phase {{ phase_expected }} --mode {{ phase_mode }})::result::no-cache" }
      else:
        - error: "the implementation phase is missing"
    - when: "!phase_begin.ok"
      then:
        - error: "could not open the implementation attempt. {{ trim(phase_begin.stderr) || 'The phase helper returned no diagnostic.' }}"
    - set: { phase_attempt_id: "{{ trim(phase_begin.stdout) }}" }
    - when: "phase_attempt_id == 'complete'"
      then:
        - info: "every phase of `{{parent_dir(plan)}}` is already implemented"
        - break: { code: 0 }
    - when: "phase_attempt_id == 'recompose'"
      then:
        - when: "phase_recomposed"
          then:
            - error: "the plan phase changed again during reconciliation"
        # The one-attempt overlay recomposes this pass at the disk phase. The
        # loop's counter keeps the pass's starting value, so `loop.until` also
        # reads the plan's phase pointer.
        - set: { phase: "{{ frontmatter(plan, 'phase') || frontmatter(plan, 'start_phase') || 1 }}" }
        - retry:
            max_attempts: 1
            with:
                phase: "{{ phase }}"
                phase_recomposed: true
    - when: "length(phase_attempt_id) != 36"
      then:
        - error: "the phase helper returned an invalid attempt identifier"
    - message: "🎬  implementing phase **#{{phase}}** of `{{parent_dir(plan)}}` (**area:** {{ ctx.area || ctx.repo }}, **agent:** {{ctx.agent}}/{{ctx.model}})"
    # `start` (not `initialize`) because a loop re-enters each phase here; the
    # body renders the same message for the agent itself.
    - when: "file_exists(log) && frontmatter(log, 'message_to_agent')"
      then:
          - message: |-
                The previous phase's agent has passed a message to this agent:

                {{file_exists(log) ? frontmatter(log, 'message_to_agent') : null}}
success:
    - set:
        phase_author: "{{ ctx.agent + '/' + (ctx.model || 'default') }}"
        phase_commit_message: "{{ commit_message || 'Implement ' + basename(dirname(plan)) + ' phase ' + phase }}"
    - when: "phase_attempt_id && phase_author && phase_commit_message && phase_mode"
      then:
        - when: "phase_spec_path"
          then:
            - set: { phase_finish: "$(claudine implementation-phase finish --plan {{ absolute(plan) }} --log {{ absolute(log) }} --spec {{ phase_spec_path }} --phase {{ '' + phase }} --attempt {{ phase_attempt_id }} --mode {{ phase_mode }} --implemented-by {{ phase_author }} --commit-message {{ phase_commit_message }})::result::no-cache" }
          else:
            - set: { phase_finish: "$(claudine implementation-phase finish --plan {{ absolute(plan) }} --log {{ absolute(log) }} --phase {{ '' + phase }} --attempt {{ phase_attempt_id }} --mode {{ phase_mode }} --implemented-by {{ phase_author }} --commit-message {{ phase_commit_message }})::result::no-cache" }
    - when: "!phase_finish"
      then:
        - error: "the implementation attempt is missing its verification inputs"
    - when: "!phase_finish.ok"
      then:
        - error: "could not verify and advance the implementation attempt. {{ trim(phase_finish.stderr) || 'The phase helper returned no diagnostic.' }}"
    - success: "Completed the implementation of <b>phase <yellow>{{phase}}</yellow></b> of the {{link(plan)}} plan"
    - message: "{{pass_icon}}  phase **{{phase}}** (_of {{total_phases}}_) of the plan `{{parent_dir(plan)}}` successfully completed ({{area}}, {{ctx.agent}}/{{ctx.model}})"
    - say: "Phase {{phase}} of the plan in the {{area}} {{ctx.area_description}}, was implemented successfully"
blocked:
    message: "💥  phase **{{phase}}** (_of {{total_phases}}_) was **blocked** because it has shell commands which were not approved for execution!"
failure:
    say: "Phase {{phase}} of a plan in {{ctx.area || ctx.repo }}, ran into problems!"
    message: "❌️  phase **{{phase}}** (_of {{total_phases}}_) failed in the plan `{{parent_dir(plan)}}` ({{area}}, {{ctx.agent}}/{{ctx.model}}: {{err.msg}})"
    effect: sad-trombone
loop:
    until: "phase >= total_phases || (frontmatter(plan, 'phase') || 0) > total_phases"
    action: "increment(phase)"
---
::block when="total_phases"
# Implement Phase {{phase}} of {{total_phases}}
::end-block
::block when="!total_phases"
# Implement Phase {{phase}}

> ⚠️ there was no `total_phases` set on this plan! This metadata missing may indicate a problem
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
- the runner opens an attempt in the log before launching you. Keep that record and append your work and verification
- add the following sections:
    - `# Implementation Log for {{parent_dir(spec)}} ({{total_phases}} phases)` for the logs title
    - `## Phase {{phase}}` for the log entries of this phase
- then add the following metadata:
    - set `spec` to "{{spec}}"
    - set `plan` to "{{plan}}"
    - set `implemented_by` to "{{ctx.agent}}/{{ctx.model}}"
    - set `started_phase` to "{{phase}}"
::end-block

::block when="file_exists(log) && (!markdown_body_empty(log) || !is_empty(frontmatter(log)))"
- the log file already has content from earlier work; keep it and append to it
- you'll need to add a new H2 section `## Phase {{phase}}` to the document for log entries during this phase of the implementation
::block when="phase > 1"
- since we are implementing phase {{phase}}, we do have the log entries for {{phase - 1}} which you can review at: {{log}}
::end-block
::end-block

::block when="file_exists(log) && frontmatter(log, 'message_to_agent')"
### Message from the Previous Phase's Agent

The agent that implemented the previous phase left this message for you:

{{file_exists(log) ? frontmatter(log, 'message_to_agent') : null}}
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
- all tests are passing (using `just test` in the {{ctx.current_package_area}} package area), and none is slow (see "A Slow Test Is a Failing Test")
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
  | xargs python3 scripts/ci/affected_scope.py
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
- record each such choice by appending an item to the `decisions_for_review`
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

- if something happened during the implementation that you think is important to know for the agent who will implement the next phase then set the `message_to_agent` property with that message and it will be passed to the agent; be sure you've provided enough context that what you're communicating is clear.
    - `message_to_agent` holds only your message: replace any message left by an earlier phase, and remove the property if you have nothing to pass on

::block when="spec"
### Spec Frontmatter

The following Frontmatter properties must be set on the spec file ({{spec}}):

::block when="!frontmatter(spec, '$schema')"
::file ../_set_spec_schema.md
::end-block
::end-block

::block when="phase == total_phases"
### Final Phase Metadata

After the work and gates are finished, set `source_code` and `documentation`
on the plan ({{plan}}) and log ({{log}}) to list the files created or updated
across all phases.
::end-block

### Record the Phase Result

Read the live `phase_attempt` mapping from {{log}}. Use its phase and UUID in
`phase_result` in the same file. Keep the runner's `phase_attempt` mapping and
attempt history intact. The runner owns the phase pointer, `completed_phase`,
`last_completed_attempt`, and the final implementation flags.

After checking off the phase tasks and recording every required check, write
the result as your final file edit. Use a nonempty `checks` list with one
entry per required check. Each entry needs the command, its outcome, and
evidence such as the test count or a report path.

```yaml
phase_result:
  phase: 2
  id: "<copy the live phase_attempt.id>"
  status: complete
  checks:
    - command: just test
      outcome: passed
      evidence: "1,200 tests passed, zero slow tests"
```

For any check the affected-scope calculator exempts, use `outcome: scope-exempt`
and add `scope: { packages: [], change_class: <reported change class> }` to
the entry. If a prerequisite prevents completion, record the problem and any
work that finished, using an empty list when applicable.

```yaml
phase_result:
  phase: 2
  id: "<copy the live phase_attempt.id>"
  status: blocked
  reason: "The required verification command could not reach the test host."
  prerequisite: "Restore access to the test host."
  completed_work: []
```

**IMPORTANT:**

::block when="ctx.area && has_skill(ctx.area)"
- use the '{{area}}' skill during the implementation
::block when="phase == total_phases"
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
